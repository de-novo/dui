// The host's async context follows worker continuations even if the
// application removes a promise's prototype or rejects with a primitive.
import { AsyncLocalStorage } from "node:async_hooks";
import { types } from "node:util";
import { promiseHooks } from "node:v8";
// @ts-expect-error jsdom has no declarations for its internal event bindings.
import rejectionEvent from "jsdom/lib/generated/idl/PromiseRejectionEvent.js";
// @ts-expect-error As above.
import idl from "jsdom/lib/generated/idl/utils.js";
// @ts-expect-error As above.
import events from "jsdom/lib/jsdom/living/helpers/events.js";
import {
  enqueueVirtualTask,
  runningMessageTarget,
  TASK_KIND_MESSAGE,
  TASK_PRIORITY_USER_VISIBLE,
} from "../time/virtual-tasks.mjs";
import { attribute, type Globals } from "./messages.mts";

type WorkerRealm = {
  global: Globals;
  target: object;
  src: string;
  active: () => boolean;
};

const realms = new WeakMap<object, WorkerRealm>();
const current = new AsyncLocalStorage<WorkerRealm>();
const rejections = new WeakMap<
  Promise<unknown>,
  { realm: WorkerRealm; reason: unknown; notified: boolean }
>();

export function installWorkerRejections(global: Globals, src: string, active: () => boolean) {
  // jsdom lists this interface only under Window. Install just its binding
  // in the worker's own constructor registry (HTML exposes it everywhere).
  rejectionEvent.install(global, ["Window"]);
  // Bundling can append a numeric suffix to the class name.
  Object.defineProperty(global.PromiseRejectionEvent, "name", { value: "PromiseRejectionEvent" });
  attribute(global, "unhandledrejection");
  attribute(global, "rejectionhandled");
  realms.set(global, { global, target: idl.implForWrapper(global), src, active });
}

/** Enter a worker for its initial evaluation or one of its virtual tasks. */
export function runWithWorker<T>(owner: object | undefined, run: () => T): T {
  const realm = owner && realms.get(owner);
  if (realm) return current.run(realm, run);
  return current.getStore() ? current.exit(run) : run();
}

function queue(realm: WorkerRealm, dispatch: () => void) {
  if (!realm.active()) return;
  const { global } = realm;
  enqueueVirtualTask(dispatch, {
    owner: global,
    messageTarget: global,
    recurring: runningMessageTarget === global,
    kind: TASK_KIND_MESSAGE,
    priority: TASK_PRIORITY_USER_VISIBLE,
  });
}

// Diagnostics must not coerce objects, run their getters or retain their
// identities. Only the worker event receives the original value.
function words(reason: unknown): string {
  if (types.isNativeError(reason)) {
    const message = Object.getOwnPropertyDescriptor(reason, "message")?.value;
    if (typeof message === "string") return message;
  }
  if (reason !== null && (typeof reason === "object" || typeof reason === "function"))
    return "Unhandled worker rejection";
  // Avoid allocating an arbitrarily long decimal string for evidence.
  if (typeof reason === "bigint" && (reason > 2n ** 256n || reason < -(2n ** 256n)))
    return "BigInt";
  return String(reason);
}

// https://html.spec.whatwg.org/multipage/webappapis.html#unhandled-promise-rejections
// The process reports rejections at the microtask checkpoint. Notify the
// responsible global in a task, which can still be canceled by its teardown.
export function routeWorkerRejection(
  promise: Promise<unknown>,
  reason: unknown,
  record: (message: string, src: string) => void,
): boolean {
  const realm = current.getStore();
  if (!realm) return false;
  const entry = { realm, reason, notified: false };
  rejections.set(promise, entry);
  queue(realm, () => {
    if (!realm.active() || !rejections.has(promise)) return;
    // A handler attached during dispatch prevents the promise becoming
    // outstanding. Node's rejectionHandled arrives after dispatch returns.
    const stop = promiseHooks.onInit((_child, parent) => {
      if (parent === promise) rejections.delete(promise);
    });
    try {
      const uncanceled = events.fireAnEvent("unhandledrejection", realm.target, rejectionEvent, {
        cancelable: true,
        promise,
        reason,
      });
      entry.notified = true;
      if (uncanceled) record(words(reason), realm.src);
    } finally {
      stop();
    }
  });
  // A closed worker's rejection must never fall through to Window.
  return true;
}

export function workerRejectionHandled(promise: Promise<unknown>) {
  const entry = rejections.get(promise);
  if (!entry) return;
  rejections.delete(promise);
  if (!entry.notified) return;
  const { realm, reason } = entry;
  queue(realm, () => {
    if (realm.active())
      events.fireAnEvent("rejectionhandled", realm.target, rejectionEvent, { promise, reason });
  });
}
