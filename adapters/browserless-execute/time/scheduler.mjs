// The Prioritized Task Scheduling API on the virtual task queue.
import { promiseHooks } from 'node:v8';
import { define, window } from '../host/sandbox.mjs';
import {
  TASK_KIND_SCHEDULER, TASK_KIND_SCHEDULER_DELAY, TASK_PRIORITY_BACKGROUND,
  TASK_PRIORITY_USER_BLOCKING, TASK_PRIORITY_USER_VISIBLE, enqueueVirtualTask, virtualTimers,
} from './virtual-tasks.mjs';

// Prioritized Task Scheduling. Scheduler tasks share the virtual task queue
// with timers and posted messages; effective priorities only choose between
// tasks that are runnable at the same virtual time. Delayed postTask calls are
// first timer tasks, as the specification requires, and enqueue their real
// scheduler task when that virtual timer fires.
const taskPriorities = new Set(['user-blocking', 'user-visible', 'background']);
function validateTaskPriority(value, label = 'priority') {
  const priority = String(value);
  if (!taskPriorities.has(priority)) throw new TypeError(`Invalid ${label}: ${priority}`);
  return priority;
}
function schedulerEffectivePriority(prioritySource, continuation) {
  const priority = typeof prioritySource === 'string'
    ? prioritySource
    : taskSignalStates.get(prioritySource)?.priority ?? 'user-visible';
  const base = priority === 'user-blocking'
    ? TASK_PRIORITY_USER_BLOCKING
    : priority === 'background'
      ? TASK_PRIORITY_BACKGROUND
      : TASK_PRIORITY_USER_VISIBLE;
  return base + (continuation ? 1 : 0);
}
const taskSignalStates = new WeakMap();
class SandboxTaskPriorityChangeEvent extends window.Event {
  constructor(type, init = {}) {
    if (init?.previousPriority === undefined) {
      throw new TypeError("Failed to construct 'TaskPriorityChangeEvent': previousPriority is required.");
    }
    const previousPriority = validateTaskPriority(init.previousPriority, 'previousPriority');
    super(type, init);
    Object.defineProperty(this, 'previousPriority', { value: previousPriority, enumerable: true });
  }
}
class SandboxTaskSignal extends window.AbortSignal {
  constructor() {
    super();
    throw new TypeError('Illegal constructor');
  }
  get priority() {
    const state = taskSignalStates.get(this);
    if (!state) throw new TypeError('Illegal invocation');
    return state.priority;
  }
  get onprioritychange() {
    return taskSignalStates.get(this)?.onprioritychange ?? null;
  }
  set onprioritychange(handler) {
    const state = taskSignalStates.get(this);
    if (!state) throw new TypeError('Illegal invocation');
    if (state.onprioritychange) this.removeEventListener('prioritychange', state.onprioritychange);
    state.onprioritychange = typeof handler === 'function' ? handler : null;
    if (state.onprioritychange) this.addEventListener('prioritychange', state.onprioritychange);
  }
  static any(signals, init = {}) {
    return createDependentTaskSignal(signals, init);
  }
}
function installTaskSignal(signal, priority) {
  Object.setPrototypeOf(signal, SandboxTaskSignal.prototype);
  taskSignalStates.set(signal, {
    priority,
    priorityChanging: false,
    onprioritychange: null,
    source: null,
    dependents: new Set(),
  });
}
function signalPriorityChange(signal, priority) {
  const state = taskSignalStates.get(signal);
  if (!state) throw new TypeError('Illegal invocation');
  if (state.priorityChanging) {
    throw new window.DOMException('The task signal priority is already changing.', 'NotAllowedError');
  }
  if (state.priority === priority) return;
  const previousPriority = state.priority;
  state.priorityChanging = true;
  try {
    state.priority = priority;
    signal.dispatchEvent(new SandboxTaskPriorityChangeEvent('prioritychange', { previousPriority }));
    for (const dependent of state.dependents) propagateTaskSignalPriority(dependent, priority);
  } finally {
    state.priorityChanging = false;
  }
}
function propagateTaskSignalPriority(signal, priority) {
  const state = taskSignalStates.get(signal);
  if (!state || state.priority === priority) return;
  const previousPriority = state.priority;
  state.priority = priority;
  for (const dependent of state.dependents) propagateTaskSignalPriority(dependent, priority);
  signal.dispatchEvent(new SandboxTaskPriorityChangeEvent('prioritychange', { previousPriority }));
}
function createDependentTaskSignal(signals, init = {}) {
  if (!signals || typeof signals[Symbol.iterator] !== 'function') {
    throw new TypeError("Failed to execute 'any' on 'TaskSignal': parameter 1 is not iterable.");
  }
  const controller = new window.AbortController();
  const result = controller.signal;
  const priorityInit = init?.priority ?? 'user-visible';
  let source = null;
  let initialPriority;
  if (typeof priorityInit === 'string') {
    initialPriority = validateTaskPriority(priorityInit);
  } else if (taskSignalStates.has(priorityInit)) {
    source = priorityInit;
    initialPriority = taskSignalStates.get(priorityInit).priority;
  } else {
    throw new TypeError("Failed to execute 'any' on 'TaskSignal': priority is neither a TaskPriority nor a TaskSignal.");
  }
  installTaskSignal(result, initialPriority);
  const resultState = taskSignalStates.get(result);
  resultState.source = source;
  if (source) taskSignalStates.get(source).dependents.add(result);
  for (const sourceSignal of signals) {
    if (!sourceSignal || typeof sourceSignal.addEventListener !== 'function') {
      throw new TypeError("Failed to execute 'any' on 'TaskSignal': parameter 1 contains a non-AbortSignal value.");
    }
    if (sourceSignal.aborted) controller.abort(sourceSignal.reason);
    else sourceSignal.addEventListener('abort', () => controller.abort(sourceSignal.reason), { once: true });
  }
  return result;
}
class SandboxTaskController extends window.AbortController {
  constructor(init = {}) {
    super();
    installTaskSignal(this.signal, validateTaskPriority(init?.priority ?? 'user-visible'));
  }
  setPriority(priority) {
    signalPriorityChange(this.signal, validateTaskPriority(priority));
  }
}

function validateSchedulerDelay(value) {
  if (value === undefined) return 0;
  const delay = Number(value);
  if (!Number.isInteger(delay) || delay < 0 || delay > Number.MAX_SAFE_INTEGER) {
    throw new TypeError("Failed to execute 'postTask' on 'Scheduler': delay is outside the supported range.");
  }
  return delay;
}
function validateSchedulerSignal(value) {
  if (value === undefined || value === null) return null;
  if (typeof value !== 'object' && typeof value !== 'function') {
    throw new TypeError("Failed to execute 'postTask' on 'Scheduler': signal is not an AbortSignal.");
  }
  if (typeof value.addEventListener !== 'function' || typeof value.removeEventListener !== 'function') {
    throw new TypeError("Failed to execute 'postTask' on 'Scheduler': signal is not an AbortSignal.");
  }
  return value;
}
function scheduleAbortableSchedulerTask({ signal, prioritySource, continuation, delay, run }) {
  let resolveTask;
  let rejectTask;
  const result = new window.Promise((resolve, reject) => {
    resolveTask = resolve;
    rejectTask = reject;
  });
  let taskId = null;
  let cancelled = false;
  let started = false;
  const abortTask = () => {
    if (cancelled || started) return;
    cancelled = true;
    if (taskId !== null) virtualTimers.delete(taskId);
    rejectTask(signal.reason);
  };
  if (signal) signal.addEventListener('abort', abortTask, { once: true });
  const enqueueRunnableTask = () => {
    if (cancelled || signal?.aborted) return;
    taskId = enqueueVirtualTask(() => {
      if (cancelled) return;
      started = true;
      if (signal) signal.removeEventListener('abort', abortTask);
      run(resolveTask, rejectTask);
    }, {
      kind: TASK_KIND_SCHEDULER,
      priority: () => schedulerEffectivePriority(prioritySource, continuation),
    });
  };
  if (delay > 0) {
    taskId = enqueueVirtualTask(enqueueRunnableTask, {
      kind: TASK_KIND_SCHEDULER_DELAY,
      delay,
      priority: TASK_PRIORITY_USER_VISIBLE,
    });
  } else {
    enqueueRunnableTask();
  }
  return result;
}
export let runningSchedulerState = null;
export function setRunningSchedulerState(schedulerState) {
  runningSchedulerState = schedulerState;
}
// Promise jobs carry scheduler continuation state in the specification. V8's
// promise-only hooks expose the jobs crossing this host boundary without exposing
// any host task source to sandboxed code. The hook is installed lazily: pages that
// never use these scheduling APIs pay no instrumentation cost. The WeakMap does
// not retain promise objects after the page releases them.
const promiseSchedulerStates = new WeakMap();
const schedulerStateAsyncFrames = [];
let schedulerContinuationHook = null;
export function ensureSchedulerContinuationTracking() {
  if (schedulerContinuationHook) return;
  schedulerContinuationHook = promiseHooks.createHook({
    init(promise) {
      if (runningSchedulerState) promiseSchedulerStates.set(promise, runningSchedulerState);
    },
    before(promise) {
      const state = promiseSchedulerStates.get(promise);
      if (!state) return;
      schedulerStateAsyncFrames.push({ promise, previous: runningSchedulerState });
      runningSchedulerState = state;
    },
    after(promise) {
      for (let index = schedulerStateAsyncFrames.length - 1; index >= 0; index -= 1) {
        if (schedulerStateAsyncFrames[index].promise !== promise) continue;
        const [frame] = schedulerStateAsyncFrames.splice(index, 1);
        runningSchedulerState = frame.previous;
        break;
      }
    },
  });
}
function sandboxPostTask(callback, options = {}) {
  ensureSchedulerContinuationTracking();
  if (typeof callback !== 'function') {
    throw new TypeError("Failed to execute 'postTask' on 'Scheduler': parameter 1 is not of type 'Function'.");
  }
  const signal = validateSchedulerSignal(options?.signal);
  const delay = validateSchedulerDelay(options?.delay);
  const explicitPriority = options?.priority === undefined ? null : validateTaskPriority(options.priority);
  const prioritySource = explicitPriority ?? (signal && taskSignalStates.has(signal) ? signal : 'user-visible');
  if (signal?.aborted) return window.Promise.reject(signal.reason);
  return scheduleAbortableSchedulerTask({
    signal,
    prioritySource,
    continuation: false,
    delay,
    run(resolveTask, rejectTask) {
      const schedulerState = { abortSource: signal, prioritySource };
      const previousSchedulerState = runningSchedulerState;
      runningSchedulerState = schedulerState;
      try {
        resolveTask(callback());
      } catch (error) {
        rejectTask(error);
      } finally {
        runningSchedulerState = previousSchedulerState;
      }
    },
  });
}
function sandboxSchedulerYield() {
  ensureSchedulerContinuationTracking();
  const inheritedState = runningSchedulerState;
  const signal = inheritedState?.abortSource ?? null;
  const prioritySource = inheritedState?.prioritySource ?? 'user-visible';
  if (signal?.aborted) return window.Promise.reject(signal.reason);
  return scheduleAbortableSchedulerTask({
    signal,
    prioritySource,
    continuation: true,
    delay: 0,
    run(resolveTask) {
      resolveTask(undefined);
    },
  });
}
const schedulerConstructionToken = Symbol('sandbox-scheduler');
class SandboxScheduler {
  constructor(token) {
    if (token !== schedulerConstructionToken) throw new TypeError('Illegal constructor');
  }
  postTask(callback, options = {}) {
    return sandboxPostTask(callback, options);
  }
  yield() {
    return sandboxSchedulerYield();
  }
}
export function installScheduler() {
  Object.defineProperty(SandboxScheduler.prototype, Symbol.toStringTag, { value: 'Scheduler', configurable: true });
  define('Scheduler', SandboxScheduler);
  define('scheduler', new SandboxScheduler(schedulerConstructionToken));
  define('TaskController', SandboxTaskController);
  define('TaskSignal', SandboxTaskSignal);
  define('TaskPriorityChangeEvent', SandboxTaskPriorityChangeEvent);
}
