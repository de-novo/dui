// Rust owns deadlines, enqueue order and recurrence. Keep live references,
// including dynamic scheduler priorities and callback receivers, in this realm.
import { define, window } from "../host/sandbox.mjs";
import { rules } from "../worker-rules.mts";
import { endTimer, observeTimer } from "./delivery-host.mts";
import { timerArguments } from "./timer-arguments.mts";

const TASK_KIND_TIMER = "timer";
const TASK_KIND_ANIMATION_FRAME = "animation-frame";
export const TASK_KIND_MESSAGE = "message";
export const TASK_KIND_SCHEDULER_DELAY = "scheduler-delay";
export const TASK_KIND_SCHEDULER = "scheduler";
export const TASK_KIND_IDLE = "idle";
export const TASK_KIND_IDLE_TIMEOUT = "idle-timeout";
export const TASK_PRIORITY_BACKGROUND = 0;
export const TASK_PRIORITY_USER_VISIBLE = 2;
export const TASK_PRIORITY_USER_BLOCKING = 4;

type Options = {
  delay?: number;
  kind?: string;
  priority?: number | (() => number);
  idleBlocks?: boolean;
  recurring?: boolean;
  repeat?: boolean;
  animationFrame?: boolean;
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

export let runningTimerCallback: Handle["callback"] | null = null;
export let runningMessageTarget: object | null = null;
export let runningTimeDependentCallback = false;
export let dispatchingViewportScroll = false;
let sweeping = false;

export function setDispatchingViewportScroll(dispatching: boolean) {
  dispatchingViewportScroll = dispatching;
}
export function setSweepScrollDispatch(dispatching: boolean) {
  sweeping = dispatching;
}

function retain(id: number, handle: Handle) {
  handles.set(id, handle);
  if (typeof handle.options.priority === "function") priorities.set(id, handle.options.priority);
}

export function enqueueVirtualTask(callback: unknown, options: Options = {}, timer = false) {
  if (typeof callback !== "function") return 0;
  const priority = options.priority ?? TASK_PRIORITY_USER_VISIBLE;
  const id = rules.dui_task_add(
    Number(options.delay),
    typeof priority === "function" ? TASK_PRIORITY_USER_VISIBLE : priority,
    options.kind === TASK_KIND_IDLE,
    options.idleBlocks !== false,
    Boolean(options.repeat),
    Boolean(options.animationFrame),
    Boolean(options.recurring),
    timer && runningTimerCallback === callback,
    dispatchingViewportScroll,
    sweeping,
  );
  if (id) retain(id, { callback: callback as Handle["callback"], options });
  return id;
}

export function scheduleVirtual(
  callback: unknown,
  delay: number,
  args: unknown[],
  repeat: boolean,
  animationFrame = false,
  owner: object = window,
) {
  return enqueueVirtualTask(
    callback,
    {
      delay,
      args,
      repeat,
      animationFrame,
      kind: animationFrame ? TASK_KIND_ANIMATION_FRAME : TASK_KIND_TIMER,
      owner,
    },
    true,
  );
}

export function nextTask() {
  for (const [id, read] of priorities) rules.dui_task_priority(id, read());
  return rules.dui_task_next();
}

function release(id: number) {
  priorities.delete(id);
  handles.delete(id);
}

export function takeTask(id: number) {
  const handle = handles.get(id);
  if (!handle) throw new Error("missing virtual callback");
  release(id);
  return handle;
}

export function beginVirtualTask(id: number, handle: Handle) {
  runningTimeDependentCallback = Boolean(rules.dui_task_start());
  if (handle.options.repeat) retain(id, handle);
  endTimer(id, false);
  runningTimerCallback = handle.callback;
  runningMessageTarget = handle.options.messageTarget ?? null;
}

export function endVirtualTask() {
  rules.dui_task_end();
  runningTimeDependentCallback = false;
  runningTimerCallback = null;
  runningMessageTarget = null;
}

export function removeTask(id: number) {
  // Test the actual JS handle first. A Wasm conversion would wrap a foreign ID.
  if (!handles.has(id)) return;
  release(id);
  rules.dui_task_remove(id);
}

export function cancelVirtualTask(id: number, kinds: string[], owner?: object) {
  const task = handles.get(id)?.options;
  if (
    task &&
    (owner === undefined || task.owner === owner) &&
    kinds.includes(task.kind ?? TASK_KIND_TIMER)
  ) {
    endTimer(id, true);
    removeTask(id);
  }
}

export function dropTimers(owner: object) {
  for (const [id, task] of handles) {
    if (task.options.owner === owner) {
      endTimer(id, true);
      removeTask(id);
    }
  }
}

export function installTimers(target: object, handlerOf: (text: string) => () => void) {
  const { timerLong, frameHandle } = timerArguments(target as Parameters<typeof timerArguments>[0]);
  const schedule =
    (repeat: boolean) =>
    (handler: string | (() => void), delay: number, ...args: unknown[]) => {
      const callback = typeof handler === "function" ? handler : handlerOf(handler);
      const id = scheduleVirtual(callback, timerLong(delay), args, repeat, false, target);
      if (id) observeTimer(id, repeat, rules.dui_task_delay(id));
      return id;
    };
  const clear = (id: number) => cancelVirtualTask(timerLong(id), [TASK_KIND_TIMER], target);
  define("setTimeout", schedule(false), target);
  define("setInterval", schedule(true), target);
  define("clearTimeout", (id: number) => clear(id), target);
  define("clearInterval", (id: number) => clear(id), target);
  define(
    "requestAnimationFrame",
    (callback: unknown) => scheduleVirtual(callback, 16, [], false, true, target),
    target,
  );
  define(
    "cancelAnimationFrame",
    (id: number) => cancelVirtualTask(frameHandle(id), [TASK_KIND_ANIMATION_FRAME], target),
    target,
  );
}
