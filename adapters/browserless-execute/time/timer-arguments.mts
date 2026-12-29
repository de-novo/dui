// The worker can only store JavaScript handles in their own realm.
// Scheduling, cancellation, requeueing and replay accounting run in Rust.
import { promiseHooks } from "node:v8";
import { virtualNow } from "./instant-host.mts";
import { define, window } from "../host/sandbox.mjs";
import { putUnits, rules, scheduler as spec, tasks } from "../worker-rules.mts";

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

// The worker must retain the page's signal objects. The Rust rule returns
// the order in which to notify the source and its dependent signals.
type State = {
  priority: number;
  notifying: boolean;
  handler: EventListener | null;
  source: AbortSignal | null;
  dependents: Set<AbortSignal>;
};
const signals = new WeakMap<AbortSignal, State>();
type PrioritySource = number | AbortSignal;

function parsePriority(value: unknown, name = "priority") {
  const label = String(value);
  putUnits(label.slice(0, spec.maxLabel + 1));
  const code = rules.dui_priority_label();
  if (code < 0) throw new TypeError(`Invalid ${name}: ${label}`);
  return code;
}

function stateOf(signal: AbortSignal) {
  const state = signals.get(signal);
  if (!state) throw new TypeError("Illegal invocation");
  return state;
}

function prioritySource(options: PostOptions, signal: AbortSignal | null): PrioritySource {
  // Preserve both observable reads. Once present, even a changed second
  // value must pass validation before a task can be scheduled.
  const explicit = options?.priority === undefined ? -1 : parsePriority(options.priority);
  const code = rules.dui_priority_source(explicit, !!signal && signals.has(signal));
  return code < 0 && signal ? signal : code;
}

function rank(source: PrioritySource, continuation: boolean) {
  return rules.dui_priority_rank(
    typeof source === "number" ? source : stateOf(source).priority,
    continuation,
  );
}

class SandboxTaskPriorityChangeEvent extends window.Event {
  constructor(type: string, init: EventInit & { previousPriority?: unknown } = {}) {
    if (init?.previousPriority === undefined) {
      throw new TypeError(
        "Failed to construct 'TaskPriorityChangeEvent': previousPriority is required.",
      );
    }
    const previousPriority =
      spec.priorities[parsePriority(init.previousPriority, "previousPriority")];
    super(type, init);
    Object.defineProperty(this, "previousPriority", { value: previousPriority, enumerable: true });
  }
}

function notify(signal: AbortSignal, priority: number, dependent = false) {
  const state = stateOf(signal);
  const order = rules.dui_priority_change(state.priority, priority, state.notifying, dependent);
  if (order === spec.busy) {
    throw new window.DOMException(
      "The task signal priority is already changing.",
      "NotAllowedError",
    );
  }
  if (order === spec.same) return;
  const previousPriority = spec.priorities[state.priority];
  const dispatch = () =>
    signal.dispatchEvent(
      new SandboxTaskPriorityChangeEvent("prioritychange", { previousPriority }),
    );
  state.priority = priority;
  state.notifying = order === spec.sourceFirst;
  try {
    if (order === spec.sourceFirst) dispatch();
    for (const child of state.dependents) notify(child, priority, true);
    if (order === spec.dependentsFirst) dispatch();
  } finally {
    state.notifying = false;
  }
}

function attach(signal: AbortSignal, code: number, source: AbortSignal | null = null) {
  Object.setPrototypeOf(signal, SandboxTaskSignal.prototype);
  signals.set(signal, {
    priority: code,
    notifying: false,
    handler: null,
    source,
    dependents: new Set(),
  });
  if (source) stateOf(source).dependents.add(signal);
  return signal;
}

class SandboxTaskSignal extends window.AbortSignal {
  constructor() {
    super();
    throw new TypeError("Illegal constructor");
  }
  get priority() {
    return spec.priorities[stateOf(this).priority];
  }
  get onprioritychange() {
    return signals.get(this)?.handler ?? null;
  }
  set onprioritychange(handler: EventListener | null) {
    const state = stateOf(this);
    if (state.handler) this.removeEventListener("prioritychange", state.handler);
    state.handler = typeof handler === "function" ? handler : null;
    if (state.handler) this.addEventListener("prioritychange", state.handler);
  }
  static any(inputs: Iterable<AbortSignal>, init: { priority?: string | AbortSignal } = {}) {
    if (!inputs || typeof inputs[Symbol.iterator] !== "function") {
      throw new TypeError("Failed to execute 'any' on 'TaskSignal': parameter 1 is not iterable.");
    }
    const controller = new window.AbortController();
    const value = init?.priority ?? spec.priorities[spec.visible];
    if (typeof value !== "string" && !signals.has(value)) {
      throw new TypeError(
        "Failed to execute 'any' on 'TaskSignal': priority is neither a TaskPriority nor a TaskSignal.",
      );
    }
    const output =
      typeof value === "string"
        ? attach(controller.signal, parsePriority(value))
        : attach(controller.signal, stateOf(value).priority, value);
    for (const signal of inputs) {
      if (!signal || typeof signal.addEventListener !== "function") {
        throw new TypeError(
          "Failed to execute 'any' on 'TaskSignal': parameter 1 contains a non-AbortSignal value.",
        );
      }
      const abort = () => controller.abort(signal.reason);
      if (signal.aborted) abort();
      else signal.addEventListener("abort", abort, { once: true });
    }
    return output;
  }
}

class SandboxTaskController extends window.AbortController {
  constructor(init: { priority?: unknown } = {}) {
    super();
    attach(this.signal, parsePriority(init?.priority ?? spec.priorities[spec.visible]));
  }
  setPriority(value: unknown) {
    notify(this.signal, parsePriority(value));
  }
}

function installSignals() {
  define("TaskController", SandboxTaskController);
  define("TaskSignal", SandboxTaskSignal);
  define("TaskPriorityChangeEvent", SandboxTaskPriorityChangeEvent);
}

// Bind V8 promise jobs to the scheduling context in which the page
// registered the reaction. Never hold a promise alive for inspection.
type Context = { source: PrioritySource; signal: AbortSignal | null };
let current: Context | null = null;

function inTask<T>(context: Context, callback: () => T) {
  const previous = current;
  current = context;
  try {
    return callback();
  } finally {
    current = previous;
  }
}

// Keep the context of the promise job that registered a continuation.
// An unrelated reaction on the same promise can have a different source.
const contexts = new WeakMap<Promise<unknown>, Context>();
const frames: { promise: Promise<unknown>; previous: Context | null }[] = [];
let hook: ReturnType<typeof promiseHooks.createHook> | undefined;

function trackContinuations() {
  if (hook) return;
  hook = promiseHooks.createHook({
    init(promise) {
      if (current) contexts.set(promise, current);
    },
    before(promise) {
      const context = contexts.get(promise);
      if (context) {
        frames.push({ promise, previous: current });
        current = context;
      }
    },
    after(promise) {
      for (let i = frames.length - 1; i >= 0; --i) {
        if (frames[i].promise !== promise) continue;
        current = frames.splice(i, 1)[0].previous;
        break;
      }
    },
  });
}

function schedule(context: Context, delay: number, callback?: () => unknown) {
  const { source, signal } = context;
  if (signal?.aborted) return window.Promise.reject(signal.reason);
  let resolve!: (value: unknown) => void;
  let reject!: (reason: unknown) => void;
  const result = new window.Promise((accept, fail) => {
    resolve = accept;
    reject = fail;
  });
  let task = 0;
  let stage = spec.newTask;
  const abort = () => advance(true);
  function advance(cancel: boolean) {
    const next = rules.dui_scheduler_step(stage, delay, cancel);
    if (next === stage) return;
    stage = next;
    if (stage === spec.aborted) {
      removeTask(task);
      reject(signal?.reason);
    } else if (stage === spec.delay) {
      task = enqueueVirtualTask(() => advance(Boolean(signal?.aborted)), {
        kind: TASK_KIND_SCHEDULER_DELAY,
        delay,
        priority: TASK_PRIORITY_USER_VISIBLE,
      });
    } else if (stage === spec.ready) {
      task = enqueueVirtualTask(() => advance(false), {
        kind: TASK_KIND_SCHEDULER,
        priority: () => rank(source, !callback),
      });
    } else if (stage === spec.started) {
      signal?.removeEventListener("abort", abort);
      if (!callback) return resolve(undefined);
      inTask(context, () => {
        try {
          resolve(callback());
        } catch (error) {
          reject(error);
        }
      });
    }
  }
  signal?.addEventListener("abort", abort, { once: true });
  advance(false);
  return result;
}

type PostOptions = { signal?: AbortSignal; delay?: unknown; priority?: unknown };
const token = Symbol("sandbox-scheduler");
class SandboxScheduler {
  constructor(key: symbol) {
    if (key !== token) throw new TypeError("Illegal constructor");
  }

  postTask(callback: () => unknown, options: PostOptions = {}) {
    trackContinuations();
    if (typeof callback !== "function") {
      throw new TypeError(
        "Failed to execute 'postTask' on 'Scheduler': parameter 1 is not of type 'Function'.",
      );
    }
    const signal = options?.signal ?? null;
    if (
      signal !== null &&
      ((typeof signal !== "object" && typeof signal !== "function") ||
        typeof signal.addEventListener !== "function" ||
        typeof signal.removeEventListener !== "function")
    ) {
      throw new TypeError(
        "Failed to execute 'postTask' on 'Scheduler': signal is not an AbortSignal.",
      );
    }
    const raw = options?.delay;
    const delay = raw === undefined ? 0 : Number(raw);
    if (!rules.dui_scheduler_delay_valid(delay)) {
      throw new TypeError(
        "Failed to execute 'postTask' on 'Scheduler': delay is outside the supported range.",
      );
    }
    const source = prioritySource(options, signal);
    return schedule({ source, signal }, delay, callback);
  }

  yield() {
    trackContinuations();
    return schedule(current ?? { signal: null, source: spec.visible }, 0);
  }
}

export function installScheduler() {
  Object.defineProperty(SandboxScheduler.prototype, Symbol.toStringTag, {
    value: "Scheduler",
    configurable: true,
  });
  define("Scheduler", SandboxScheduler);
  define("scheduler", new SandboxScheduler(token));
  installSignals();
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
  trackContinuations();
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
    inTask({ source: spec.background, signal: null }, () => handle.callback(deadline));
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
