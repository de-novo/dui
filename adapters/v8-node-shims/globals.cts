// Leaving with step C: the globals Node gives and V8 has not, set before the worker bundle runs.
// Web classes that the worker never needs outside a window are absent and throw with their name.
import { absent, host } from "./host.cts";
const text: typeof import("./text.cts") = require("./text.cts");
const process: typeof import("./process.cts") = require("./process.cts");
const buffer: typeof import("./buffer.cts") = require("./buffer.cts");
const timers: typeof import("./timers.cts") = require("./timers.cts");
const url: typeof import("./url.cts") = require("./url.cts");
const consoleModule: typeof import("./console.cts") = require("./console.cts");
const crypto: typeof import("./crypto.cts") = require("./crypto.cts");
const webFetch: typeof import("./web-fetch.cts") = require("./web-fetch.cts");
// The Streams standard; pages see these classes (host/platform-globals.mjs copies them).
const webStreams = require("web-streams-polyfill") as Record<string, unknown>;
const assert: typeof import("./assert.cts") = require("./assert.cts");
const asyncHooks: typeof import("./async-hooks.cts") = require("./async-hooks.cts");
const diagnosticsChannel: typeof import("./diagnostics-channel.cts") = require("./diagnostics-channel.cts");
const dns: typeof import("./dns.cts") = require("./dns.cts");
const events: typeof import("./events.cts") = require("./events.cts");
const fs: typeof import("./fs.cts") = require("./fs.cts");
const fsPromises: typeof import("./fs-promises.cts") = require("./fs-promises.cts");
const http: typeof import("./http.cts") = require("./http.cts");
const http2: typeof import("./http2.cts") = require("./http2.cts");
const moduleShim: typeof import("./module.cts") = require("./module.cts");
const net: typeof import("./net.cts") = require("./net.cts");
const os: typeof import("./os.cts") = require("./os.cts");
const path: typeof import("./path.cts") = require("./path.cts");
const perfHooks: typeof import("./perf-hooks.cts") = require("./perf-hooks.cts");
const querystring: typeof import("./querystring.cts") = require("./querystring.cts");
const sqlite: typeof import("./sqlite.cts") = require("./sqlite.cts");
const stream: typeof import("./stream.cts") = require("./stream.cts");
const streamWeb: typeof import("./stream-web.cts") = require("./stream-web.cts");
const tls: typeof import("./tls.cts") = require("./tls.cts");
const util: typeof import("./util.cts") = require("./util.cts");
const utilTypes: typeof import("./util-types.cts") = require("./util-types.cts");
const v8: typeof import("./v8.cts") = require("./v8.cts");
const vm: typeof import("./vm.cts") = require("./vm.cts");
const workerThreads: typeof import("./worker-threads.cts") = require("./worker-threads.cts");
const zlib: typeof import("./zlib.cts") = require("./zlib.cts");

/** Every Node module by its name, once: the worker bundle reads them from here (build.rs). */
const nodeModules: Record<string, unknown> = {
  assert,
  async_hooks: asyncHooks,
  buffer,
  console: consoleModule,
  crypto,
  diagnostics_channel: diagnosticsChannel,
  dns,
  events,
  fs,
  "fs/promises": fsPromises,
  http,
  http2,
  module: moduleShim,
  net,
  os,
  path,
  perf_hooks: perfHooks,
  process,
  querystring,
  sqlite,
  stream,
  "stream/web": streamWeb,
  timers,
  tls,
  url,
  util,
  "util/types": utilTypes,
  v8,
  vm,
  worker_threads: workerThreads,
  zlib,
};

/** An event of the host's own objects; windows have jsdom's. */
class HostEvent {
  readonly type: string;
  target: unknown = null;
  defaultPrevented = false;
  constructor(type: string) {
    this.type = String(type);
  }
  preventDefault(): void {
    this.defaultPrevented = true;
  }
  stopPropagation(): void {}
  stopImmediatePropagation(): void {}
}

type EventListener = ((event: HostEvent) => void) | { handleEvent(event: HostEvent): void };

class HostEventTarget {
  #listeners = new Map<string, { listener: EventListener; once: boolean }[]>();
  addEventListener(
    type: string,
    listener: EventListener | null,
    options?: boolean | { once?: boolean; signal?: AbortSignal },
  ): void {
    if (!listener) return;
    const list = this.#listeners.get(type) ?? [];
    if (list.some((entry) => entry.listener === listener)) return;
    const once = typeof options === "object" && Boolean(options.once);
    list.push({ listener, once });
    this.#listeners.set(type, list);
    if (typeof options === "object" && options.signal) {
      options.signal.addEventListener("abort", () => this.removeEventListener(type, listener), {
        once: true,
      });
    }
  }
  removeEventListener(type: string, listener: EventListener | null): void {
    const list = this.#listeners.get(type);
    if (list)
      this.#listeners.set(
        type,
        list.filter((entry) => entry.listener !== listener),
      );
  }
  dispatchEvent(event: HostEvent): boolean {
    event.target = this;
    for (const entry of (this.#listeners.get(event.type) ?? []).slice()) {
      if (entry.once) this.removeEventListener(event.type, entry.listener);
      if (typeof entry.listener === "function") entry.listener.call(this, event);
      else entry.listener.handleEvent(event);
    }
    return !event.defaultPrevented;
  }
}

class HostDOMException extends Error {
  readonly code: number;
  constructor(message = "", name = "Error") {
    super(message);
    this.name = name;
    this.code = name === "AbortError" ? 20 : name === "TimeoutError" ? 23 : 0;
  }
}

class HostAbortSignal extends HostEventTarget {
  aborted = false;
  reason: unknown = undefined;
  onabort: ((event: HostEvent) => void) | null = null;
  throwIfAborted(): void {
    if (this.aborted) throw this.reason;
  }
  /** Used by the controller only. */
  signalAbort(reason: unknown): void {
    if (this.aborted) return;
    this.aborted = true;
    this.reason = reason ?? new HostDOMException("This operation was aborted", "AbortError");
    const event = new HostEvent("abort");
    this.onabort?.call(this, event);
    this.dispatchEvent(event);
  }
  static abort(reason?: unknown): HostAbortSignal {
    const signal = new HostAbortSignal();
    signal.signalAbort(reason);
    return signal;
  }
  static timeout(delay: number): HostAbortSignal {
    const signal = new HostAbortSignal();
    timers
      .setTimeout(
        () =>
          signal.signalAbort(
            new HostDOMException("The operation was aborted due to timeout", "TimeoutError"),
          ),
        delay,
      )
      .unref();
    return signal;
  }
  static any(signals: HostAbortSignal[]): HostAbortSignal {
    const combined = new HostAbortSignal();
    for (const signal of signals) {
      if (signal.aborted) {
        combined.signalAbort(signal.reason);
        break;
      }
      signal.addEventListener("abort", () => combined.signalAbort(signal.reason), { once: true });
    }
    return combined;
  }
}

class HostAbortController {
  readonly signal = new HostAbortSignal();
  abort(reason?: unknown): void {
    this.signal.signalAbort(reason);
  }
}

/** The structured clone of plain data, as the worker hands it between its own parts. */
function structuredClone<T>(value: T, seen = new Map<unknown, unknown>()): T {
  if (typeof value !== "object" || value === null) {
    if (typeof value === "function" || typeof value === "symbol")
      throw new HostDOMException(`${String(value)} could not be cloned.`, "DataCloneError");
    return value;
  }
  if (seen.has(value)) return seen.get(value) as T;
  const remember = <U,>(copy: U): U => (seen.set(value, copy), copy);
  if (value instanceof Date) return remember(new Date(value.getTime())) as T;
  if (value instanceof RegExp) return remember(new RegExp(value.source, value.flags)) as T;
  if (value instanceof ArrayBuffer) return remember(value.slice(0)) as T;
  if (ArrayBuffer.isView(value)) {
    const view = value as unknown as Uint8Array;
    const Kind = view.constructor as new (buffer: ArrayBuffer, offset: number, length: number) => T;
    const copy = view.buffer.slice(
      view.byteOffset,
      view.byteOffset + view.byteLength,
    ) as ArrayBuffer;
    return remember(
      new Kind(
        copy,
        0,
        view.byteLength / ((view as { BYTES_PER_ELEMENT?: number }).BYTES_PER_ELEMENT ?? 1),
      ),
    );
  }
  if (value instanceof Map) {
    const copy = remember(new Map());
    for (const [key, entry] of value)
      copy.set(structuredClone(key, seen), structuredClone(entry, seen));
    return copy as T;
  }
  if (value instanceof Set) {
    const copy = remember(new Set());
    for (const entry of value) copy.add(structuredClone(entry, seen));
    return copy as T;
  }
  if (value instanceof Error) {
    const copy = remember(new (value.constructor as ErrorConstructor)(value.message));
    copy.stack = value.stack;
    return copy as T;
  }
  const copy = remember(Array.isArray(value) ? [] : {}) as Record<string, unknown>;
  for (const key of Object.keys(value))
    copy[key] = structuredClone((value as Record<string, unknown>)[key], seen);
  return copy as T;
}

const performance = {
  timeOrigin: Date.now() - host.monotonicNow(),
  now: () => host.monotonicNow(),
  mark: () => undefined,
  measure: () => undefined,
  getEntriesByName: () => [],
  getEntriesByType: () => [],
  clearMarks: () => undefined,
  clearMeasures: () => undefined,
  toJSON() {
    return { timeOrigin: this.timeOrigin };
  },
};

const absentWebClasses = [
  "TextDecoderStream",
  "TextEncoderStream",
  "CompressionStream",
  "DecompressionStream",
  "Blob",
  "File",
  "FormData",
  "MessageChannel",
  "MessagePort",
  "MessageEvent",
  "BroadcastChannel",
  "WebSocket",
  "EventSource",
  "CustomEvent",
  "Navigator",
  "navigator",
];

/** `require` of the bundle's CommonJS parts: Node's modules only; jsdom asks `require.resolve` for
 * its XHR worker file, which dui writes beside the worker and never runs. */
function bundleRequire(name: string): unknown {
  const key = String(name).replace(/^node:/, "");
  if (Object.hasOwn(nodeModules, key)) return nodeModules[key];
  throw new Error(`dui's V8 host has no module '${name}'`);
}
bundleRequire.resolve = (name: string) => {
  if (!name.startsWith("./")) throw new Error(`dui's V8 host resolves no module '${name}'`);
  return path.join(path.dirname(process.argv[1]), name);
};

const globals: Record<string, unknown> = {
  __duiNode: nodeModules,
  require: bundleRequire,
  global: globalThis,
  process,
  Buffer: buffer.Buffer,
  setTimeout: timers.setTimeout,
  clearTimeout: timers.clearTimeout,
  setInterval: timers.setInterval,
  clearInterval: timers.clearInterval,
  setImmediate: timers.setImmediate,
  clearImmediate: timers.clearImmediate,
  queueMicrotask: (callback: () => void) => {
    if (typeof callback !== "function")
      throw new TypeError('The "callback" argument must be of type function');
    Promise.resolve().then(callback);
  },
  TextEncoder: text.TextEncoder,
  TextDecoder: text.TextDecoder,
  URL: url.URL,
  URLSearchParams: url.URLSearchParams,
  Event: HostEvent,
  EventTarget: HostEventTarget,
  DOMException: HostDOMException,
  AbortController: HostAbortController,
  AbortSignal: HostAbortSignal,
  structuredClone: <T,>(value: T) => structuredClone(value),
  atob: buffer.atob,
  btoa: buffer.btoa,
  performance,
  console: new consoleModule.Console(process.stdout, process.stderr),
  crypto: crypto.webcrypto,
  ReadableStream: webStreams.ReadableStream,
  WritableStream: webStreams.WritableStream,
  TransformStream: webStreams.TransformStream,
  ByteLengthQueuingStrategy: webStreams.ByteLengthQueuingStrategy,
  CountQueuingStrategy: webStreams.CountQueuingStrategy,
  Headers: webFetch.Headers,
  Request: webFetch.Request,
  Response: webFetch.Response,
  fetch: webFetch.fetch,
};
for (const name of absentWebClasses) globals[name] = absent(name);

for (const [name, value] of Object.entries(globals)) {
  Object.defineProperty(globalThis, name, {
    value,
    writable: true,
    configurable: true,
    enumerable: false,
  });
}
