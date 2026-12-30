// The worker can only store JavaScript handles in their own realm.
// Scheduling, cancellation, requeueing and replay accounting run in Rust.
import { virtualNow } from "./instant-host.mts";
import { define, window } from "../host/sandbox.mjs";
import { putUnits, rules, tasks } from "../worker-rules.mts";

// Web IDL numeric conversion must use the caller's realm, including the
// original TypeError and the observable valueOf / toString calls.
export function timerArguments(realm: Pick<typeof globalThis, "Int32Array" | "Uint32Array">) {
  const signed = realm.Int32Array.of.bind(realm.Int32Array);
  const unsigned = realm.Uint32Array.of.bind(realm.Uint32Array);
  return {
    timerLong: (value: number) => signed(value)[0],
    frameHandle: (value: number) => unsigned(value)[0],
  };
}

export const {
  MESSAGE: TASK_KIND_MESSAGE,
  IDLE: TASK_KIND_IDLE,
  IDLE_TIMEOUT: TASK_KIND_IDLE_TIMEOUT,
} = tasks.kinds;
export const { BACKGROUND: TASK_PRIORITY_BACKGROUND, USER_VISIBLE: TASK_PRIORITY_USER_VISIBLE } =
  tasks.priorities;
type Options = {
  delay?: number;
  kind?: string;
  priority?: number;
  idleBlocks?: boolean;
  recurring?: boolean;
  repeat?: boolean;
  hostCompletion?: boolean;
  owner?: object;
  messageTarget?: object | null;
  args?: unknown[];
};
type Handle = {
  callback: (...args: unknown[]) => unknown;
  options: Options;
};
const handles = new Map<number, Handle>();
export const pendingTasks = rules.dui_task_count;
export const idleDeadline = rules.dui_task_idle_deadline;

let runningTimerCallback: Handle["callback"] | null = null;
export let runningMessageTarget: object | null = null;
export let dispatchingViewportScroll = false;

export function setDispatchingViewportScroll(dispatching: boolean) {
  dispatchingViewportScroll = dispatching;
  rules.dui_task_scroll(dispatching);
}
export const setSweepScrollDispatch = rules.dui_task_sweep;

function retain(id: number, handle: Handle) {
  handles.set(id, handle);
}

export function enqueueVirtualTask(
  callback: unknown,
  options: Options = {},
  timer = false,
  exposed = false,
) {
  const delay = Number(options.delay);
  putUnits(options.kind ?? tasks.kinds.TIMER);
  const id = rules.dui_task_add(
    typeof callback === "function",
    delay,
    options.priority ?? Number.NaN,
    options.idleBlocks !== false,
    !!options.repeat,
    !!options.recurring,
    timer,
    callback === runningTimerCallback,
    options.hostCompletion === true,
    exposed,
  );
  if (id) retain(id, { callback: callback as Handle["callback"], options });
  return id;
}

export function scheduleVirtual(
  callback: unknown,
  delay: number,
  args: unknown[],
  repeat: boolean,
) {
  return enqueueVirtualTask(callback, { delay, args, repeat, owner: window }, true);
}

function release(id: number) {
  handles.delete(id);
}
export function removeTask(id: number) {
  // Check the original key before the Wasm boundary can coerce it.
  if (!handles.has(id)) return;
  rules.dui_task_remove(id);
  release(id);
}

export function cancelVirtualTask(id: number, kinds: string[], owner?: object) {
  const handle = handles.get(id);
  if (!handle) return;
  for (const kind of kinds) {
    putUnits(kind);
    if (rules.dui_task_cancel(id, owner === undefined || owner === handle.options.owner, false))
      release(id);
  }
}

export function dropTimers(owner: object) {
  for (const [id, handle] of handles) {
    if (rules.dui_task_cancel(id, owner === handle.options.owner, true)) release(id);
  }
}

let detached: Handle | undefined;
export function detachTask() {
  const id = rules.dui_task_id();
  detached = handles.get(id);
  release(id);
}

export function enterTask() {
  if (!detached) throw new Error("missing virtual callback");
  if (rules.dui_task_repeat()) retain(rules.dui_task_id(), detached);
  runningTimerCallback = detached.callback;
  runningMessageTarget = detached.options.messageTarget ?? null;
  return detached;
}

export function leaveTask() {
  detached = undefined;
  runningTimerCallback = null;
  runningMessageTarget = null;
}

export function installTimers(target: object, handlerOf: (text: string) => () => void) {
  const { timerLong, frameHandle } = timerArguments(target as Parameters<typeof timerArguments>[0]);
  const schedule =
    (repeat: boolean) =>
    (handler: string | (() => void), delay: number, ...args: unknown[]) => {
      const callback = typeof handler === "function" ? handler : handlerOf(handler);
      return enqueueVirtualTask(
        callback,
        { delay: timerLong(delay), args, repeat, owner: target },
        true,
        true,
      );
    };
  const clear = (id: number) => cancelVirtualTask(timerLong(id), [tasks.kinds.TIMER], target);
  define("setTimeout", schedule(false), target);
  define("setInterval", schedule(true), target);
  define("clearTimeout", (id: number) => clear(id), target);
  define("clearInterval", (id: number) => clear(id), target);
  define(
    "requestAnimationFrame",
    (callback: unknown) =>
      enqueueVirtualTask(
        callback,
        { kind: tasks.kinds.FRAME, delay: tasks.frameMs, owner: target },
        true,
      ),
    target,
  );
  define(
    "cancelAnimationFrame",
    (id: number) => cancelVirtualTask(frameHandle(id), [tasks.kinds.FRAME], target),
    target,
  );
}

// The callback receiver remains the same live handle as in the previous
// worker. Only the first successful claim can dispatch the idle pair.
class SandboxIdleDeadline {
  _deadline: number;
  _didTimeout: boolean;
  constructor(deadline: number, didTimeout: boolean) {
    this._deadline = deadline;
    this._didTimeout = didTimeout;
  }
  timeRemaining() {
    return rules.dui_idle_remaining(this._deadline);
  }
  get didTimeout() {
    return this._didTimeout;
  }
}

function consume(id: number) {
  const timeout = rules.dui_idle_claim(id);
  if (timeout < 0) return false;
  removeTask(id);
  if (timeout) removeTask(timeout);
  return true;
}

function sandboxRequestIdleCallback(
  callback: (deadline: SandboxIdleDeadline) => void,
  options: { timeout?: unknown } = {},
) {
  if (typeof callback !== "function") {
    throw new TypeError(
      "Failed to execute 'requestIdleCallback' on 'Window': parameter 1 is not of type 'Function'.",
    );
  }
  const timeout = options?.timeout === undefined ? 0 : Number(options.timeout);
  const mode = rules.dui_idle_timeout(timeout);
  if (mode < 0)
    throw new TypeError(
      "Failed to execute 'requestIdleCallback' on 'Window': The provided timeout is invalid.",
    );
  const handle = {
    callback,
    idleId: 0,
    timeoutId: null as number | null,
    cancelled: false,
    finished: false,
  };
  function fire(didTimeout: boolean) {
    const at = didTimeout ? virtualNow() : idleDeadline();
    if (!consume(handle.idleId)) return;
    handle.finished = true;
    const deadline = new SandboxIdleDeadline(at, didTimeout);
    handle.callback(deadline);
  }

  handle.idleId = enqueueVirtualTask(() => fire(false), {
    kind: TASK_KIND_IDLE,
    priority: -1,
    idleBlocks: false,
  });
  if (mode) {
    handle.timeoutId = enqueueVirtualTask(() => fire(true), {
      kind: TASK_KIND_IDLE_TIMEOUT,
      delay: timeout,
      priority: TASK_PRIORITY_BACKGROUND,
      idleBlocks: false,
    });
  }
  rules.dui_idle_register(handle.idleId, handle.timeoutId ?? 0);
  return handle.idleId;
}

function sandboxCancelIdleCallback(id: unknown) {
  consume(Number(id));
}

export function installIdleCallbacks() {
  Object.defineProperty(SandboxIdleDeadline.prototype, Symbol.toStringTag, {
    value: "IdleDeadline",
    configurable: true,
  });
  define("requestIdleCallback", sandboxRequestIdleCallback);
  define("cancelIdleCallback", sandboxCancelIdleCallback);
  define("IdleDeadline", SandboxIdleDeadline);
}
