// Live Node streams, application callbacks and Fetch objects never cross the worker boundary.
import { Readable, Writable } from "node:stream";
import { wallClockNow } from "./host/wall-clock.mts";
import { endlessTimers, entryIsIdle } from "./server-timers.mts";
import type { bindRequest } from "./server-request.mts";

type Prepared = NonNullable<ReturnType<typeof bindRequest>>;
interface Diagnostics {
  unfinishedResponse?: boolean;
}
interface Context {
  waitUntil(promise: unknown): void;
}

class MemoryRequest extends Readable {
  declare url: string;
  declare method: string;
  declare headers: Record<string, string | string[]>;
  declare httpVersion: string;
  declare httpVersionMajor: number;
  declare httpVersionMinor: number;
  declare socket: { encrypted: boolean; remoteAddress: undefined };
  declare connection: MemoryRequest["socket"];
  constructor(url: string, method: string, headers: Record<string, string>) {
    super();
    this.url = url;
    this.method = method;
    this.headers = headers;
    this.httpVersion = "1.1";
    this.httpVersionMajor = 1;
    this.httpVersionMinor = 1;
    this.socket = { encrypted: true, remoteAddress: undefined };
    this.connection = this.socket;
  }
  get headersDistinct() {
    const out: Record<string, string[]> = {};
    for (const [key, value] of Object.entries(this.headers))
      out[key] = Array.isArray(value) ? value : [String(value)];
    return out;
  }
  _read() {
    this.push(null);
  }
}
class MemoryResponse extends Writable {
  statusCode = 200;
  statusMessage = "";
  headers = new Map<string, unknown>();
  buffers: Buffer[] = [];
  headersSent = false;
  socket = null;
  connection = null;
  _write(chunk: Buffer | string, _encoding: BufferEncoding, callback: () => void) {
    this.buffers.push(Buffer.isBuffer(chunk) ? chunk : Buffer.from(chunk));
    callback();
  }
  end(chunk?: unknown, ...rest: unknown[]): this {
    const args = typeof chunk === "string" || Buffer.isBuffer(chunk) ? [chunk, ...rest] : rest;
    return Reflect.apply(super.end, this, args) as this;
  }
  setHeader(name: unknown, value: unknown) {
    this.headers.set(String(name).toLowerCase(), value);
    return this;
  }
  getHeader(name: unknown) {
    return this.headers.get(String(name).toLowerCase());
  }
  getHeaders() {
    return Object.fromEntries(this.headers);
  }
  getHeaderNames() {
    return [...this.headers.keys()];
  }
  hasHeader(name: unknown) {
    return this.headers.has(String(name).toLowerCase());
  }
  removeHeader(name: unknown) {
    this.headers.delete(String(name).toLowerCase());
  }
  appendHeader(name: unknown, value: unknown) {
    const key = String(name).toLowerCase();
    const prior = this.headers.get(key);
    this.headers.set(
      key,
      prior === undefined ? value : [...(Array.isArray(prior) ? prior : [prior]), value],
    );
    return this;
  }
  writeHead(status: number, message?: unknown, headers?: object) {
    this.statusCode = status;
    if (typeof message === "string") this.statusMessage = message;
    const object = typeof message === "object" && message !== null ? message : headers;
    if (object) for (const [name, value] of Object.entries(object)) this.setHeader(name, value);
    this.headersSent = true;
    return this;
  }
  flushHeaders() {
    this.headersSent = true;
  }
  _implicitHeader() {}
}
/**
 * Waits for the end of a response that its handler left open. One that never ends, because nothing
 * is left to continue it or because timers repeat without end, is told and keeps what it wrote.
 */
async function responseEnd(response: MemoryResponse, diagnostics: Diagnostics) {
  if (response.writableEnded) return;
  const ended = new Promise<void>((resolve) => {
    response.once("finish", resolve);
  });
  await Promise.race([ended, entryIsIdle(() => response.writableEnded), endlessTimers]);
  // A browser also shows what such a response has sent, so this is no missing input.
  if (!response.writableEnded) diagnostics.unfinishedResponse = true;
}
export async function renderNodeStyle(
  handler: (req: MemoryRequest, res: MemoryResponse, context: Context) => unknown,
  prepared: Prepared,
  diagnostics: Diagnostics,
  started: number,
) {
  const { method, headers, target } = prepared;
  const req = new MemoryRequest(target, method, headers);
  const res = new MemoryResponse();
  const pending: Promise<unknown>[] = [];
  const ctx = {
    waitUntil(promise: unknown) {
      pending.push(Promise.resolve(promise));
    },
  };
  await beforeEndlessTimers(handler(req, res, ctx));
  await responseEnd(res, diagnostics);
  if (res.writableEnded) await beforeEndlessTimers(Promise.allSettled(pending));
  const html = Buffer.concat(res.buffers).toString("utf8");
  return {
    status: res.statusCode ?? 0,
    headers: res.getHeaders(),
    html,
    diagnostics,
    metrics: { wallMs: Math.round(wallClockNow() - started), rssBytes: process.memoryUsage().rss },
  };
}
export async function renderWebStyle(
  handler: (request: Request, context: Context & { read: (file: string) => unknown }) => unknown,
  owner: unknown,
  serverAsset: (file: string) => unknown,
  prepared: Prepared,
  diagnostics: Diagnostics,
  started: number,
) {
  const { method, headers, url } = prepared;
  const pending: Promise<unknown>[] = [];
  const response = await handler.call(
    owner,
    new Request(url, {
      method,
      headers,
    }),
    {
      waitUntil(promise: unknown) {
        pending.push(Promise.resolve(promise));
      },
      read: serverAsset,
    },
  );
  if (!(response instanceof Response))
    throw new Error("built server handler did not return a Response");
  await Promise.allSettled(pending);
  return {
    status: response.status,
    headers: Object.fromEntries(response.headers),
    html: await response.text(),
    diagnostics,
    metrics: { wallMs: Math.round(wallClockNow() - started), rssBytes: process.memoryUsage().rss },
  };
}
/** What the entry gives, unless its timers reach their bound first. */
export function beforeEndlessTimers(work: unknown) {
  return Promise.race([
    work,
    endlessTimers.then(() => {
      const error = new Error(
        "the server entry gave no answer before its recurring timers reached their bound",
      );
      throw Object.assign(error, { code: "endless-timers" });
    }),
  ]);
}
