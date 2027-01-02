// The scope of a `Worker`: the DOM in Rust without a document, in an instance of its own.
import type vm from "node:vm";
import wasm from "dui-dom.wasm";
import { createDocument, type Worker } from "../objects.mts";
import { live, ownerOf } from "./current.mts";
import { hooks } from "./hooks.mts";
import { collect } from "./v8.mts";

/** Each document and each worker gets an instance of its own, with its own memory. */
export const compiled = new WebAssembly.Module(wasm);
// The module has a copy. Who takes the bytes over does not keep them, which ends four megabytes.
structuredClone(wasm.buffer, { transfer: [wasm.buffer] });

/** The result of a page that used an API that is not built would be wrong. Nothing can catch it. */
export function end(error: Error) {
  process.stderr.write(`${error.stack ?? error.message}\n`);
  process.exit(1);
}

/** The interfaces that the worker of dui gives a `Worker`. */
const EXPOSED = [
  "AbortController",
  "AbortSignal",
  "Blob",
  "DOMException",
  "ErrorEvent",
  "Event",
  "EventTarget",
  "File",
  "FormData",
  "MessageEvent",
  "PromiseRejectionEvent",
];
const reports = new WeakMap<object, (error: unknown) => void>();
/** Who hears of an exception that a listener in this scope threw. */
export const reportTo = (scope: object, report: (error: unknown) => void) =>
  void reports.set(scope, report);

export function openScope(scope: object) {
  if (ownerOf(scope)) return;
  const none = (what: string) => () => {
    throw new Error(`a worker has no ${what}`);
  };
  const host: Worker = {
    report: (error) => reports.get(scope)?.(error),
    refused: end,
    collect,
    later: (run) => hooks.later(run, scope),
    activate: none("elements"),
    supports: none("elements"),
    leave: none("navigation"),
    reload: none("navigation"),
    traverse: none("history"),
    scroll: () => 0,
    usedSize: none("elements"),
    loseFocus: none("focus"),
    notImplemented: none("page"),
  };
  const own = createDocument(compiled, scope as vm.Context, host, EXPOSED);
  live.add(own);
  own.call("open_worker", []);
}
