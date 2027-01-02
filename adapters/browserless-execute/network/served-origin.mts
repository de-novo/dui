// The page of a running local server: every resource of its one origin is read over HTTP, by
// the web's own rules, whatever tool made it. The bytes land as files below the artifact root, so
// every reader of the runtime (modules, styles, fonts, images) and the evidence stay the same.
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  renameSync,
  writeFileSync,
} from "node:fs";
import path from "node:path";
import { MessageChannel, Worker, receiveMessageOnPort } from "node:worker_threads";
import { CALLER_WATCH, ownedByDui } from "../host/caller.mts";
import { sha256Hex } from "../host/digest.mjs";
import {
  baseUrl,
  callerProcess,
  clockStandsAt,
  followMode,
  htmlPath,
  readsCaller,
  root,
  servedAddress,
  servedMode,
} from "../host/options.mts";
import { wallClockNow } from "../host/wall-clock.mts";
import { putUnits, rules, resourceResult } from "../worker-rules.mts";
import { network } from "./ledger.mts";
import { noteServedInput } from "./served-inputs.mts";

/** How the server answered for the document. dui keeps this beside it. */
type Origin = {
  status: number;
  type: string | null;
  final: string;
  /** The `Date` of the answer, and when it came. */
  date: string | null;
  receivedAt: number;
};
type Reply = Origin & {
  id: number;
  body: Uint8Array | null;
  startedMs: number;
  endedMs: number;
  error?: string;
  cacheControl?: string | null;
};
export type ServedFile = { url: string; file: string; type: string | null };
/** One answer: `fetched` once an element asked for it, `freshUntil` as its Cache-Control says. */
type Answer = { served: ServedFile | null; fetched: boolean; freshUntil: number };

export const servedOrigin = servedMode ? new URL(baseUrl).origin : null;

// As for loopback reads in Rust, only a pause in the answer is limited.
export const RESOURCE_IDLE_MS = 30_000;
export const RESOURCE_TIMEOUT = `No response bytes for ${RESOURCE_IDLE_MS / 1000} seconds`;

// The HTTP client lives in a thread: the runtime asks for a module while the graph is being
// built, which is synchronous, and the thread keeps many requests open at the same time.
const CLIENT = `${CALLER_WATCH}
const { workerData } = require('node:worker_threads');
const http = require('node:http');
const { signal, port, origin, address, follow, caller, idleMs, timeoutReason } = workerData;
const flag = new Int32Array(signal);
// A followed page has a pipe that only its caller holds open.
const input = follow && require('node:fs').fstatSync(0);
if (input && (input.isFIFO() || input.isSocket())) {
  const { Socket } = require('node:net');
  const pipe = new Socket({ fd: 0, readable: true, writable: false });
  pipe.once('end', endProcess).once('error', endProcess).resume();
} else if (caller) {
  // The page itself reads this pipe, or there is none.
  watchCaller(caller);
}
// A URL names localhost or an address; localhost is the address that the document came from.
const lookup = (host, options, found) => {
  const family = address.includes(':') ? 6 : 4;
  process.nextTick(() => options.all ? found(null, [{ address, family }]) : found(null, address, family));
};
const agent = new http.Agent({ keepAlive: true, maxSockets: 24, ...(address ? { lookup } : {}) });
function get(url, headers, hops, done) {
  const fail = (error) => done({ status: 0, error: String(error), final: url, type: null, date: null, receivedAt: Date.now(), body: null });
  const target = new URL(url);
  if (target.protocol === 'blob:') return fail('unsupported object URL');
  if (target.origin !== origin) return fail('another origin');
  const request = http.get(target, { agent, headers }, (response) => {
    const { statusCode: status, headers: h } = response;
    if (status >= 300 && status < 400 && h.location && hops < 5) {
      response.destroy();
      if (!URL.canParse(h.location, url)) return fail('invalid redirect');
      return get(new URL(h.location, url).href, headers, hops + 1, done);
    }
    const receivedAt = Date.now();
    const parts = [];
    response.on('data', (part) => parts.push(part));
    response.on('end', () => done({ status, final: url, type: h['content-type'] ?? null, cacheControl: h['cache-control'] ?? null, date: h.date ?? null, receivedAt, body: Buffer.concat(parts) }));
    response.on('error', fail);
  });
  request.setTimeout(idleMs, () => {
    fail(timeoutReason);
    request.destroy();
  });
  request.on('error', fail);
}
port.on('message', ({ id, url, headers }) => {
  const startedMs = performance.now();
  // Both the request and its response can report the same interruption.
  let finished = false;
  get(url, headers, 0, (reply) => {
    if (finished) return;
    finished = true;
    port.postMessage({ id, startedMs, endedMs: performance.now(), ...reply });
    Atomics.add(flag, 0, 1);
    Atomics.notify(flag, 0);
  });
});
`;
const flag = new Int32Array(new SharedArrayBuffer(4));
const { port1, port2 } = new MessageChannel();
let nextId = 1;
const asked = new Map<string, number>();
const replies = new Map<number, Reply>();
const answers = new Map<string, Answer>();
const urls = new Map<string, ServedFile>();
let documentOrigin: Origin | null = null;
/** The file of the script that was loaded last from each path. */
const newestScripts = new Map<string, string>();
/** Where the scripts of the document came from. */
export const scriptAddresses = new Set<string>();
export const servedStatistics = {
  requests: 0,
  scripts: 0,
  bytes: 0,
  waitedMs: 0,
  /** The document is the server's page for an address that it does not have. */
  missingPage: false,
};

if (servedMode) {
  // A thread starts with a look at the folder that it works in, and a caller that is gone can have
  // taken the page's folder along: the thread would fail, and the page wait for it for ever.
  process.chdir(path.parse(root).root);
  const client = new Worker(CLIENT, {
    eval: true,
    workerData: {
      signal: flag.buffer,
      port: port2,
      origin: servedOrigin,
      address: servedAddress,
      follow: followMode && !ownedByDui && !readsCaller,
      caller: ownedByDui ? null : callerProcess,
      idleMs: RESOURCE_IDLE_MS,
      timeoutReason: RESOURCE_TIMEOUT,
    },
    transferList: [port2],
  });
  client.unref();
  port1.unref();
}

// A server may answer these otherwise than a script of the same address.
function keyOf(url: string, destination: string) {
  putUnits(destination);
  return rules.dui_served_separate() ? `${destination} ${url}` : url;
}
// The server of a single-page app answers an address that it does not have with the page of the
// app. That is no image and no font, whatever the page says.
function isPageInPlace(destination: string, { type, body }: Reply) {
  putUnits(destination + (type ?? ""));
  if (!rules.dui_served_check_html(destination.length)) return false;
  putUnits(Buffer.from(body ?? []).toString("latin1"));
  return Boolean(rules.dui_served_html_body());
}
/** The page that a browser shows for a document that the server does not have. `get_page` of
 * dui-loopback has the same rule. */
function isMissingPage({ status, type, body }: Reply) {
  const kind = (type ?? "").split(";")[0].trim().toLowerCase();
  return status === 404 && kind === "text/html" && /\S/.test(Buffer.from(body ?? []).toString());
}
/** Asks for a resource that will be needed soon; a later read finds it on its way. */
export function requestServed(url: string, destination = "script") {
  const key = keyOf(url, destination);
  if (answers.has(key) || asked.has(key)) return;
  const id = nextId++;
  asked.set(key, id);
  servedStatistics.requests += 1;
  putUnits(destination);
  port1.postMessage({
    id,
    url,
    headers: {
      accept: resourceResult(rules.dui_resource_headers()),
      "sec-fetch-dest": destination,
      "user-agent": "dui",
    },
  });
}
function waitFor(id: number): Reply {
  const started = wallClockNow();
  for (;;) {
    const seen = Atomics.load(flag, 0);
    for (let next = receiveMessageOnPort(port1); next; next = receiveMessageOnPort(port1)) {
      replies.set(next.message.id, next.message);
    }
    const reply = replies.get(id);
    if (reply) {
      replies.delete(id);
      servedStatistics.waitedMs += wallClockNow() - started;
      return reply;
    }
    Atomics.wait(flag, 0, seen);
  }
}
// The time an answer may be used again without asking (RFC 9111, 4.2), as wall clock time.
function freshUntil(cacheControl: string | null | undefined): number {
  putUnits(cacheControl ?? "");
  const age = rules.dui_served_age();
  return age < 0 ? 0 : wallClockNow() + age * 1000;
}
// The document that dui read right before this page began. A server can drop its last update when it
// is asked for a document, so such a server is asked by dui alone.
function givenDocument(): Reply | null {
  const answer = `${htmlPath}.answer`;
  if (!existsSync(answer)) return null;
  const origin: Origin = JSON.parse(readFileSync(answer, "utf8"));
  return { ...origin, id: 0, body: readFileSync(htmlPath!), startedMs: 0, endedMs: 0 };
}
/** Puts the document of the page in the place of the one that ran before it, and sets the clock.
 * The same document keeps its time: a page that is loaded again only to be compared or kept open
 * comes to the same. */
export function openDocument() {
  const page = servedFile(baseUrl, "document");
  if (!page || !documentOrigin) throw new Error(`the local server does not answer ${baseUrl}`);
  const beside = `${htmlPath}.from`;
  const isKnown = existsSync(beside) && readFileSync(htmlPath!).equals(readFileSync(page.file));
  const prior: Origin = isKnown ? JSON.parse(readFileSync(beside, "utf8")) : documentOrigin;
  const { date, receivedAt } = prior;
  if (!isKnown) copyFileSync(page.file, htmlPath!);
  // Keep the clock, including on a change of status for the same HTML.
  const { status, type, final } = documentOrigin;
  if (!isKnown || prior.status !== status || prior.type !== type || prior.final !== final) {
    writeFileSync(beside, JSON.stringify({ status, type, final, date, receivedAt }));
  }
  clockStandsAt(date, receivedAt);
}
function answerOf(url: string, destination: string): Answer {
  const key = keyOf(url, destination);
  const known = answers.get(key);
  if (known) return known;
  const given = destination === "document" ? givenDocument() : null;
  if (!given) requestServed(url, destination);
  const reply = given ?? waitFor(asked.get(key)!);
  asked.delete(key);
  if (reply.error) {
    network.failed.push({ url, type: destination, source: "local-server", reason: reply.error });
    // A document failure ends the execution before a network report is written.
    if (destination === "document")
      throw new Error(`the local server does not answer ${url}: ${reply.error}`);
  }
  if (destination === "document") {
    const { status, type, final, date, receivedAt } = reply;
    documentOrigin = { status, type, final, date, receivedAt };
  }
  const isMissing = destination === "document" && isMissingPage(reply);
  if (isMissing) servedStatistics.missingPage = true;
  const served = savedFile(key, url, isMissing ? { ...reply, status: 200 } : reply);
  if (served && destination === "script") {
    newestScripts.set(new URL(url).pathname, served.file);
    servedStatistics.scripts += 1;
  }
  noteServedInput(
    url,
    destination,
    isPageInPlace(destination, reply) ? null : served && reply.body,
  );
  const answer = {
    served,
    fetched: false,
    freshUntil: freshUntil(reply.cacheControl),
  };
  answers.set(key, answer);
  return answer;
}
// Another answer for the same address is another file: what was read before stays as it was.
function savedFile(
  key: string,
  url: string,
  reply: Pick<Reply, "status" | "body" | "final" | "type">,
): ServedFile | null {
  if (reply.status < 200 || reply.status >= 300 || !reply.body) return null;
  const body = Buffer.from(reply.body);
  servedStatistics.bytes += body.length;
  const name = path.posix.basename(new URL(url).pathname).replace(/[^\w.-]/g, "_") || "index";
  const identity = `${sha256Hex(key).slice(0, 16)}-${sha256Hex(body).slice(0, 12)}`;
  const file = path.join(root, "served", `${identity}-${name}`);
  mkdirSync(path.dirname(file), { recursive: true });
  writeFileSync(`${file}.part`, body);
  renameSync(`${file}.part`, file);
  const served = { url: reply.final, file, type: reply.type };
  urls.set(file, served);
  return served;
}
/** Keeps `body`, which the page read from the project's file at the address `url`. */
export function keepFile(url: string, body: Uint8Array, type: string | null): string | null {
  noteServedInput(url, "empty", body);
  return savedFile(url, url, { status: 200, body, final: url, type })?.file ?? null;
}
/** The file with the latest answer for `url`, or null for anything but a success. */
export function servedFile(url: string, destination = "script"): ServedFile | null {
  return answerOf(url, destination).served;
}
/** An element fetches `url`: the server is asked again unless its last answer is still fresh. */
export function fetchServed(url: string, destination = "script"): ServedFile | null {
  const key = keyOf(url, destination);
  const known = answers.get(key);
  if (known?.fetched && known.freshUntil <= wallClockNow()) answers.delete(key);
  const answer = answerOf(url, destination);
  answer.fetched = true;
  return answer.served;
}
/** Whether another version of the script in `file` was loaded since. */
export function isReplaced(file: string): boolean {
  const served = urls.get(file);
  const newest = served && newestScripts.get(new URL(served.url).pathname);
  return newest !== undefined && newest !== file;
}
export function servedAt(file: string): ServedFile | undefined {
  return urls.get(file);
}
