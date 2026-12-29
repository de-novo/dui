// The host's async context follows worker continuations even if the
// application removes a promise's prototype or rejects with a primitive.
import { AsyncLocalStorage } from "node:async_hooks";
import { toUSVString, types } from "node:util";
import { promiseHooks } from "node:v8";
// @ts-expect-error jsdom has no declarations for its internal event bindings.
import rejectionEvent from "jsdom/lib/generated/idl/PromiseRejectionEvent.js";
import { dispatch } from "./events.mts";
import { noteUncaught } from "../host/error-handles.mts";
import { rules, workerReasons, workers as op } from "../worker-rules.mts";
import {
  enqueueVirtualTask,
  runningMessageTarget,
  TASK_KIND_MESSAGE,
  TASK_PRIORITY_USER_VISIBLE,
} from "../time/timer-arguments.mts";
import type { Globals } from "./messages.mts";

type WorkerRealm = {
  global: Globals;
  pending?: Promise<unknown>[];
  error: (cause: unknown) => void;
  src: string;
  active: () => boolean;
};

const realms = new WeakMap<object, WorkerRealm>();
const current = new AsyncLocalStorage<WorkerRealm>();
const rejections = new WeakMap<
  Promise<unknown>,
  { realm: WorkerRealm; reason: unknown; notified: boolean }
>();

export function installWorkerRejections(
  global: Globals,
  src: string,
  active: () => boolean,
  error: (cause: unknown) => void,
) {
  // jsdom lists this interface only under Window. Install just its binding
  // in the worker's own constructor registry (HTML exposes it everywhere).
  rejectionEvent.install(global, ["Window"]);
  // Bundling can append a numeric suffix to the class name.
  Object.defineProperty(global.PromiseRejectionEvent, "name", { value: "PromiseRejectionEvent" });
  realms.set(global, { global, error, src, active });
}

/** Enter a worker for its initial evaluation or one of its virtual tasks. */
export function runWithWorker<T>(owner: object | undefined, run: () => T): T {
  const realm = owner && realms.get(owner);
  if (realm) return current.run(realm, run);
  return current.getStore() ? current.exit(run) : run();
}

function queue(realm: WorkerRealm, deliver: () => Promise<void>) {
  if (!realm.active()) return;
  const { global } = realm;
  enqueueVirtualTask(deliver, {
    owner: global,
    hostCompletion: true,
    messageTarget: global,
    recurring: runningMessageTarget === global,
    kind: TASK_KIND_MESSAGE,
    priority: TASK_PRIORITY_USER_VISIBLE,
  });
}

// Diagnostics must not coerce objects, run their getters or retain their
// identities. Only the worker event receives the original value.
function words(reason: unknown): string {
  const isError = types.isNativeError(reason);
  const message = isError && Object.getOwnPropertyDescriptor(reason, "message")?.value;
  const isObject = reason !== null && (typeof reason === "object" || typeof reason === "function");
  let kind = isObject ? op.REASON_OBJECT : op.REASON_OTHER;
  if (isError) kind = op.REASON_ERROR;
  else if (typeof reason === "bigint") kind = op.REASON_BIGINT;
  const beyond = typeof reason === "bigint" && (reason > longest || reason < -longest);
  const choice = rules.dui_worker_words(kind, typeof message === "string", beyond);
  if (choice === op.WORDS_MESSAGE) return message;
  return workerReasons[choice] ?? String(reason);
}
const longest = 2n ** BigInt(op.BIGINT_BITS);

let kept = 0;
export function recordWorkerFailure(
  type: "worker-error" | "worker-unhandled-rejection",
  message: string,
  src: string,
) {
  const units = rules.dui_worker_diagnostic_units(kept);
  if (!units) return;
  kept++;
  noteUncaught({
    type,
    message: toUSVString(message.slice(0, units)),
    src: toUSVString(src.slice(0, units)),
  });
}

// https://html.spec.whatwg.org/multipage/webappapis.html#notify-about-rejected-promises
// The process reports rejections at the microtask checkpoint. Notify the
// responsible global in a task, which can still be canceled by its teardown.
export function routeWorkerRejection(promise: Promise<unknown>, reason: unknown): boolean {
  const realm = current.getStore();
  if (!realm) return false;
  // A closed worker's rejection must never fall through to Window.
  const action = rules.dui_worker_rejection(op.REJECTED, realm.active(), !!realm.pending, false);
  if (action === op.DISCARD) return true;
  rejections.set(promise, { realm, reason, notified: false });
  const batch = (realm.pending ??= []);
  batch.push(promise);
  if (action === op.BUFFER) return true;
  queue(realm, async () => {
    // Rejections created by these listeners belong to the next checkpoint.
    realm.pending = undefined;
    for (const pending of batch) {
      const entry = rejections.get(pending);
      if (!entry) continue;
      if (
        rules.dui_worker_rejection(op.NOTIFY, realm.active(), false, entry.notified) !== op.DISPATCH
      )
        continue;
      const { reason } = entry;
      // A handler attached during dispatch prevents the promise becoming
      // outstanding. Keep the hook through each callback's microtask checkpoint.
      const stop = promiseHooks.onInit((_child, parent) => {
        if (parent === pending) rejections.delete(pending);
      });
      try {
        const uncanceled = await dispatch(
          realm.global,
          { type: "unhandledrejection", promise: pending, reason },
          realm.error,
        );
        entry.notified = true;
        if (uncanceled) recordWorkerFailure("worker-unhandled-rejection", words(reason), realm.src);
      } finally {
        stop();
      }
    }
  });
  return true;
}

export function workerRejectionHandled(promise: Promise<unknown>) {
  const entry = rejections.get(promise);
  if (!entry) return;
  rejections.delete(promise);
  const { realm, reason } = entry;
  if (rules.dui_worker_rejection(op.HANDLED, realm.active(), false, entry.notified) !== op.ENQUEUE)
    return;
  queue(realm, async () => {
    if (realm.active())
      await dispatch(realm.global, { type: "rejectionhandled", promise, reason }, realm.error);
  });
}
