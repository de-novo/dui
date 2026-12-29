// The worker can only store JavaScript handles in their own realm.
// Scheduling, cancellation, requeueing and replay accounting run in Rust.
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
  SCHEDULER_DELAY: TASK_KIND_SCHEDULER_DELAY,
  SCHEDULER: TASK_KIND_SCHEDULER,
  IDLE: TASK_KIND_IDLE,
  IDLE_TIMEOUT: TASK_KIND_IDLE_TIMEOUT,
} = tasks.kinds;
export const {
  BACKGROUND: TASK_PRIORITY_BACKGROUND,
  USER_VISIBLE: TASK_PRIORITY_USER_VISIBLE,
  USER_BLOCKING: TASK_PRIORITY_USER_BLOCKING,
} = tasks.priorities;
type Options = {
  delay?: number;
  kind?: string;
  priority?: number | (() => number);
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
const priorities = new Map<number, () => number>();
export const pendingTasks = rules.dui_task_count;
export const idleDeadline = rules.dui_task_idle_deadline;

type ActiveCallback = Handle["callback"] | ((documentId: number) => void);
export let runningTimerCallback: ActiveCallback | null = null;
export let runningMessageTarget: object | null = null;
export let runningTimeDependentCallback = false;
export let dispatchingViewportScroll = false;

export function setDispatchingViewportScroll(dispatching: boolean) {
  dispatchingViewportScroll = dispatching;
  rules.dui_task_scroll(dispatching);
}
export const setSweepScrollDispatch = rules.dui_task_sweep;

function retain(id: number, handle: Handle) {
  handles.set(id, handle);
  if (typeof handle.options.priority === "function") priorities.set(id, handle.options.priority);
}

export function enqueueVirtualTask(
  callback: unknown,
  options: Options = {},
  timer = false,
  exposed = false,
) {
  const delay = Number(options.delay);
  const priority = options.priority;
  putUnits(options.kind ?? tasks.kinds.TIMER);
  const id = rules.dui_task_add(
    typeof callback === "function",
    delay,
    typeof priority === "number" ? priority : Number.NaN,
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

export function readTaskPriorities() {
  for (const [id, read] of priorities) rules.dui_task_priority(id, read());
}

function release(id: number) {
  handles.delete(id);
  priorities.delete(id);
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

export function enterCallback(callback: ActiveCallback) {
  runningTimerCallback = callback;
  runningTimeDependentCallback = !!rules.dui_task_timed();
}

export function enterTask() {
  if (!detached) throw new Error("missing virtual callback");
  if (rules.dui_task_repeat()) retain(rules.dui_task_id(), detached);
  enterCallback(detached.callback);
  runningMessageTarget = detached.options.messageTarget ?? null;
  return detached;
}

export function leaveTask() {
  detached = undefined;
  runningTimerCallback = null;
  runningMessageTarget = null;
  runningTimeDependentCallback = false;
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
