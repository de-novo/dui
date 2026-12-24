// The page of a running local server: every resource of its one origin is read over HTTP, by
// the web's own rules, whatever tool made it. The bytes land as files below the artifact root, so
// every reader of the runtime (modules, styles, fonts, images) and the evidence stay the same.
import { mkdirSync, renameSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { MessageChannel, Worker, receiveMessageOnPort } from 'node:worker_threads';
import { sha256Hex } from '../host/digest.mjs';
import { baseUrl, root, servedMode } from '../host/options.mjs';
import { wallClockNow } from '../host/wall-clock.mjs';

type Reply = {
  id: number; status: number; type: string | null; final: string; body: Uint8Array | null;
  startedMs: number; endedMs: number; error?: string;
};
export type ServedFile = { url: string; file: string; type: string | null };

export const servedOrigin = servedMode ? new URL(baseUrl).origin : null;

// The HTTP client lives in a thread: the runtime asks for a module while the graph is being
// built, which is synchronous, and the thread keeps many requests open at the same time.
const CLIENT = `
const { parentPort, workerData } = require('node:worker_threads');
const http = require('node:http');
const { signal, port, origin } = workerData;
const flag = new Int32Array(signal);
const agent = new http.Agent({ keepAlive: true, maxSockets: 24 });
function get(url, headers, hops, done) {
  const target = new URL(url);
  if (target.origin !== origin) return done({ status: 0, error: 'another origin', final: url, type: null, body: null });
  const request = http.get(target, { agent, headers }, (response) => {
    const { statusCode: status, headers: h } = response;
    if (status >= 300 && status < 400 && h.location && hops < 5) {
      response.resume();
      return get(new URL(h.location, url).href, headers, hops + 1, done);
    }
    const parts = [];
    response.on('data', (part) => parts.push(part));
    response.on('end', () => done({ status, final: url, type: h['content-type'] ?? null, body: Buffer.concat(parts) }));
    response.on('error', (error) => done({ status: 0, error: String(error), final: url, type: null, body: null }));
  });
  request.on('error', (error) => done({ status: 0, error: String(error), final: url, type: null, body: null }));
}
port.on('message', ({ id, url, headers }) => {
  const startedMs = performance.now();
  get(url, headers, 0, (reply) => {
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
const files = new Map<string, ServedFile | null>();
const urls = new Map<string, ServedFile>();
export const servedStatistics = { requests: 0, bytes: 0, waitedMs: 0 };

if (servedMode) {
  const client = new Worker(CLIENT, {
    eval: true, workerData: { signal: flag.buffer, port: port2, origin: servedOrigin }, transferList: [port2],
  });
  client.unref();
  port1.unref();
}

const ACCEPT: Record<string, string> = {
  document: 'text/html,application/xhtml+xml', style: 'text/css,*/*;q=0.1',
};
function keyOf(url: string, destination: string) {
  return destination === 'document' || destination === 'style' ? `${destination} ${url}` : url;
}
/** Asks for a resource that will be needed soon; a later read finds it on its way. */
export function requestServed(url: string, destination = 'script') {
  const key = keyOf(url, destination);
  if (files.has(key) || asked.has(key)) return;
  const id = nextId++;
  asked.set(key, id);
  servedStatistics.requests += 1;
  port1.postMessage({
    id, url, headers: { accept: ACCEPT[destination] ?? '*/*', 'sec-fetch-dest': destination, 'user-agent': 'dui' },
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
    Atomics.wait(flag, 0, seen, 5000);
  }
}
/** The file that holds what the server answered for `url`, or null for anything but a success. */
export function servedFile(url: string, destination = 'script'): ServedFile | null {
  const key = keyOf(url, destination);
  const known = files.get(key);
  if (known !== undefined) return known;
  requestServed(url, destination);
  const reply = waitFor(asked.get(key)!);
  asked.delete(key);
  if (reply.status < 200 || reply.status >= 300 || !reply.body) {
    files.set(key, null);
    return null;
  }
  const body = Buffer.from(reply.body);
  servedStatistics.bytes += body.length;
  const name = path.posix.basename(new URL(url).pathname).replace(/[^\w.-]/g, '_') || 'index';
  const file = path.join(root, 'served', `${sha256Hex(key).slice(0, 16)}-${name}`);
  mkdirSync(path.dirname(file), { recursive: true });
  writeFileSync(`${file}.part`, body);
  renameSync(`${file}.part`, file);
  const served = { url: reply.final, file, type: reply.type };
  files.set(key, served);
  urls.set(file, served);
  return served;
}
export function servedAt(file: string): ServedFile | undefined {
  return urls.get(file);
}
