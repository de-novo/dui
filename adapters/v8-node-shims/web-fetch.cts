// Leaving with step D (fetch and XHR ours, undici out): Headers, Request and Response as jsdom's
// request interceptor and the worker's resource answers use them, over the polyfill's web streams.
import { absent } from "./host.cts";
const text: typeof import("./text.cts") = require("./text.cts");

type Chunk = Uint8Array;

// The Streams standard from web-streams-polyfill; it stays until the web interfaces move to Rust.
const webStreams = require("web-streams-polyfill") as {
  ReadableStream: typeof globalThis.ReadableStream & {
    from<T>(chunks: Iterable<T> | AsyncIterable<T>): globalThis.ReadableStream<T>;
  };
};
const { ReadableStream } = webStreams;
type ReadableStream = globalThis.ReadableStream<Chunk>;

type HeadersInit = Headers | Record<string, string> | Iterable<[string, string]>;

/** Names in lower case, values joined with ", " as the Fetch standard combines them. */
class Headers {
  #entries: [string, string][] = [];
  constructor(init?: HeadersInit) {
    if (!init) return;
    const pairs =
      init instanceof Headers
        ? [...init]
        : Symbol.iterator in init
          ? [...(init as Iterable<[string, string]>)]
          : Object.entries(init);
    for (const [name, value] of pairs) this.append(name, value);
  }
  append(name: string, value: string): void {
    this.#entries.push([String(name).toLowerCase(), String(value).trim()]);
  }
  set(name: string, value: string): void {
    this.delete(name);
    this.append(name, value);
  }
  delete(name: string): void {
    const key = String(name).toLowerCase();
    this.#entries = this.#entries.filter(([entry]) => entry !== key);
  }
  get(name: string): string | null {
    const key = String(name).toLowerCase();
    const values = this.#entries.filter(([entry]) => entry === key).map(([, value]) => value);
    return values.length === 0 ? null : values.join(", ");
  }
  getSetCookie(): string[] {
    return this.#entries.filter(([entry]) => entry === "set-cookie").map(([, value]) => value);
  }
  has(name: string): boolean {
    return this.get(name) !== null;
  }
  forEach(callback: (value: string, name: string, headers: Headers) => void): void {
    for (const [name, value] of this) callback(value, name, this);
  }
  *entries(): IterableIterator<[string, string]> {
    const names = [...new Set(this.#entries.map(([name]) => name))].sort();
    for (const name of names) yield [name, this.get(name) as string];
  }
  *keys(): IterableIterator<string> {
    for (const [name] of this.entries()) yield name;
  }
  *values(): IterableIterator<string> {
    for (const [, value] of this.entries()) yield value;
  }
  [Symbol.iterator](): IterableIterator<[string, string]> {
    return this.entries();
  }
}

type BodyInit = string | Uint8Array | ArrayBuffer | ReadableStream | null | undefined;

function bytesOf(body: Exclude<BodyInit, ReadableStream | null | undefined>): Chunk {
  if (typeof body === "string") return new text.TextEncoder().encode(body);
  if (body instanceof ArrayBuffer) return new Uint8Array(body);
  return new Uint8Array(body.buffer, body.byteOffset, body.byteLength);
}

/** The body of a request or a response: a stream, read once. */
class Body {
  readonly body: ReadableStream | null;
  #used = false;
  constructor(body: BodyInit) {
    if (body === null || body === undefined) this.body = null;
    else if (body instanceof ReadableStream) this.body = body;
    else this.body = ReadableStream.from([bytesOf(body)]);
  }
  get bodyUsed(): boolean {
    return this.#used;
  }
  async bytes(): Promise<Uint8Array> {
    if (this.#used) throw new TypeError("Body is unusable: Body has already been read");
    this.#used = true;
    const parts: Chunk[] = [];
    if (this.body)
      for await (const part of this.body as unknown as AsyncIterable<Chunk>) parts.push(part);
    const bytes = new Uint8Array(parts.reduce((sum, part) => sum + part.length, 0));
    let at = 0;
    for (const part of parts) {
      bytes.set(part, at);
      at += part.length;
    }
    return bytes;
  }
  async arrayBuffer(): Promise<ArrayBuffer> {
    const bytes = await this.bytes();
    return bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) as ArrayBuffer;
  }
  async text(): Promise<string> {
    return new text.TextDecoder().decode(await this.bytes());
  }
  async json(): Promise<unknown> {
    return JSON.parse(await this.text());
  }
}

interface RequestInit {
  method?: string;
  headers?: HeadersInit;
  body?: BodyInit;
  signal?: AbortSignal | null;
  referrer?: string;
  duplex?: string;
}

class Request extends Body {
  readonly url: string;
  readonly method: string;
  readonly headers: Headers;
  readonly signal: AbortSignal | null;
  readonly referrer: string;
  constructor(input: string | URL | Request, init: RequestInit = {}) {
    super(init.body);
    const from = input instanceof Request ? input : undefined;
    this.url = from ? from.url : new URL(String(input)).href;
    this.method = (init.method ?? from?.method ?? "GET").toUpperCase();
    this.headers = new Headers(init.headers ?? from?.headers);
    this.signal = init.signal ?? from?.signal ?? null;
    this.referrer = init.referrer ?? from?.referrer ?? "about:client";
  }
}

interface ResponseInit {
  status?: number;
  statusText?: string;
  headers?: HeadersInit;
}

class Response extends Body {
  readonly status: number;
  readonly statusText: string;
  readonly headers: Headers;
  readonly type = "default";
  readonly url = "";
  readonly redirected = false;
  constructor(body?: BodyInit, init: ResponseInit = {}) {
    super(body);
    this.status = init.status ?? 200;
    if (this.status < 200 || this.status > 599)
      throw new RangeError(`init["status"] must be in the range of 200 to 599, inclusive.`);
    this.statusText = init.statusText ?? "";
    this.headers = new Headers(init.headers);
  }
  get ok(): boolean {
    return this.status >= 200 && this.status < 300;
  }
}

const exported = { Headers, Request, Response, fetch: absent("fetch") };
export = exported;
