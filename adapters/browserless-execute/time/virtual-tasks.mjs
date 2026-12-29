// The virtual task queue: timers, frames, messages and idle work in one deterministic order.
import { define, window } from '../host/sandbox.mjs';
import { virtualNow } from './instant-host.mts';
import { observeTimer, endTimer } from './delivery-host.mts';
import { timerArguments } from './timer-arguments.mts';
import { TIME_STATE_HORIZON_MS, settleTime } from './time-states.mts';

// Virtual timers inside the application context. The host event loop stays real;
// application-visible callbacks are queued and drained in increasing virtual time.
let nextTimerId = 1;

export const virtualTimers = new Map();
export const MAX_DISTANT_TIMER_DEPTH = 512;
export let runningTimeDependentCallback = false;
// The callback function a virtual timer is running, through its microtask checkpoint.
export let runningTimerCallback = null;
let runningAnimationFrame = false;
// HTML "update the rendering" runs the scroll steps (which fire `scroll`) before it runs
// the animation frame callbacks, and the callback map is read at that later step. A frame
// requested while a viewport `scroll` event is dispatched therefore runs in the same
// rendering update, before that frame is painted: it is part of the scroll's own frame,
// not a later time state a reader may or may not reach.
export let dispatchingViewportScroll = false;
export function setDispatchingViewportScroll(dispatching) {
  dispatchingViewportScroll = dispatching;
}
// The viewport sweep moves the viewport so viewport intersection observers receive
// entries for the whole measured document. The `scroll` events it fires are a side
// effect of that mechanism: a reader at the initial position never fires them. A task
// scheduled while such an event is dispatched, and the tasks it schedules in turn, can
// still change the document, so their mutations stay time-dependent, but their due
// times are not time states of the page. Intersection callbacks are not covered.
let sweepScrollDispatch = false;
export function setSweepScrollDispatch(dispatching) {
  sweepScrollDispatch = dispatching;
}
let runningSweepInduced = false;
export let runningCallbackStateTime = null;
// A timer can reschedule itself through a fresh closure, a posted message
// or a microtask. Follow the chain, not callback identity. Only count new
// delays longer than the entire state horizon after settle, preserving
// pre-scheduled one-shots and zero-delay continuations at the same time.
let distantTimerDepth = 0;
const TASK_KIND_TIMER = 'timer';
const TASK_KIND_ANIMATION_FRAME = 'animation-frame';
export const TASK_KIND_MESSAGE = 'message';
export const TASK_KIND_SCHEDULER_DELAY = 'scheduler-delay';
export const TASK_KIND_SCHEDULER = 'scheduler';
export const TASK_KIND_IDLE = 'idle';
export const TASK_KIND_IDLE_TIMEOUT = 'idle-timeout';
export const TASK_PRIORITY_BACKGROUND = 0;
export const TASK_PRIORITY_USER_VISIBLE = 2;
export const TASK_PRIORITY_USER_BLOCKING = 4;
// The idle callback specification lets the user agent decide when an idle
// period starts, capped at 50 ms. This executor uses a deterministic policy:
// idle work starts only when no non-idle virtual task is runnable and the next
// non-idle task is at least one full capped idle period away (or absent).
export const IDLE_PERIOD_CAP_MS = 50;
export let runningMessageTarget = null;
export function beginVirtualTask(task) {
  runningTimeDependentCallback = !task.scrollFrame && settleTime !== null && virtualNow() >= settleTime;
  runningAnimationFrame = Boolean(task.animationFrame);
  runningCallbackStateTime = typeof task.stateTime === 'number' ? task.stateTime : virtualNow();
  runningSweepInduced = Boolean(task.sweepInduced);
  distantTimerDepth = task.distantTimerDepth;
  runningTimerCallback = task.callback;
  runningMessageTarget = task.messageTarget;
}
export function endVirtualTask() {
  runningTimeDependentCallback = false;
  runningAnimationFrame = false;
  distantTimerDepth = 0;
  runningCallbackStateTime = null;
  runningSweepInduced = false;
  runningTimerCallback = null;
  runningMessageTarget = null;
}

function virtualTaskPriority(task) {
  return typeof task.priority === 'function' ? task.priority() : task.priority ?? TASK_PRIORITY_USER_VISIBLE;
}
// Map traversal is enqueue order. Keep the first equal-priority candidate:
// an interval keeps its cancellation ID when it rejoins the back of the queue.
function preferSameTimeTask(best, id, task) {
  const priority = virtualTaskPriority(task);
  if (!best || priority > best.priority) {
    return { id, timer: task, priority };
  }
  return best;
}
export function chooseVirtualTask() {
  let due = null;
  let idle = null;
  let earliestIdleBlocker = Infinity;
  for (const [id, task] of virtualTimers) {
    if (task.kind === TASK_KIND_IDLE) {
      if (!idle) idle = { id, timer: task, priority: virtualTaskPriority(task) };
      continue;
    }
    if (task.time <= virtualNow()) due = preferSameTimeTask(due, id, task);
    if (task.idleBlocks !== false && task.time > virtualNow()) earliestIdleBlocker = Math.min(earliestIdleBlocker, task.time);
  }
  if (due) return due;
  if (idle && earliestIdleBlocker - virtualNow() >= IDLE_PERIOD_CAP_MS) return idle;

  let future = null;
  for (const [id, task] of virtualTimers) {
    if (task.kind === TASK_KIND_IDLE) continue;
    const priority = virtualTaskPriority(task);
    if (!future
      || task.time < future.timer.time
      || (task.time === future.timer.time && priority > future.priority)) {
      future = { id, timer: task, priority };
    }
  }
  return future;
}
export function enqueueVirtualTask(callback, options = {}) {
  if (typeof callback !== 'function') return 0;
  const id = nextTimerId++;
  const ms = Math.max(0, Number(options.delay) || 0);
  const time = virtualNow() + ms;
  // A zero-delay task continues the callback that scheduled it. Its state time is the
  // originating callback's time, recursively; a positive delay starts a time of its own.
  const stateTime = ms === 0 && runningCallbackStateTime !== null ? runningCallbackStateTime : time;
  virtualTimers.set(id, {
    callback,
    hostCompletion: options.hostCompletion === true,
    args: options.args ?? [],
    time,
    stateTime,
    repeat: Boolean(options.repeat),
    interval: ms,
    animationFrame: Boolean(options.animationFrame),
    recurring: Boolean(options.recurring),
    distantTimerDepth: distantTimerDepth + Number(ms > TIME_STATE_HORIZON_MS &&
      settleTime !== null && runningCallbackStateTime !== null &&
      runningCallbackStateTime - settleTime > TIME_STATE_HORIZON_MS),
    scrollFrame: Boolean(options.scrollFrame),
    sweepInduced: (sweepScrollDispatch && dispatchingViewportScroll) || runningSweepInduced,
    kind: options.kind ?? TASK_KIND_TIMER,
    priority: options.priority ?? TASK_PRIORITY_USER_VISIBLE,
    messageTarget: options.messageTarget ?? null,
    owner: options.owner,
    idleBlocks: options.idleBlocks !== false,
  });
  return id;
}
export function scheduleVirtual(callback, delay, args, repeat, animationFrame = false, owner = window) {
  // A frame requested from a frame callback continues an animation loop, and a
  // timer that schedules its own callback again continues a timer loop: both are
  // recurring work, the same as an interval.
  const scrollFrame = animationFrame && dispatchingViewportScroll && !runningAnimationFrame;
  const recurring = repeat
    || (animationFrame && runningAnimationFrame)
    || (!animationFrame && runningTimerCallback !== null && runningTimerCallback === callback);
  return enqueueVirtualTask(callback, {
    delay,
    args,
    repeat,
    animationFrame,
    recurring,
    scrollFrame,
    kind: animationFrame ? TASK_KIND_ANIMATION_FRAME : TASK_KIND_TIMER,
    owner,
  });
}
export function cancelVirtualTask(id, kinds, owner) {
  const task = virtualTimers.get(id);
  if (task && (owner === undefined || task.owner === owner) && kinds.includes(task.kind)) {
    endTimer(id, true);
    virtualTimers.delete(id);
  }
}
/** Puts the timers and the frames of one window on the virtual task queue. `handlerOf` turns text into a function. */
export function installTimers(target, handlerOf) {
  const { timerLong, frameHandle } = timerArguments(target);
  const schedule = (repeat) => (handler, delay, ...args) => {
    const callback = typeof handler === 'function' ? handler : handlerOf(handler);
    const id = scheduleVirtual(callback, timerLong(delay), args, repeat, false, target);
    if (id) observeTimer(id, repeat, virtualTimers.get(id).interval);
    return id;
  };
  define('setTimeout', schedule(false), target);
  define('setInterval', schedule(true), target);
  define('clearTimeout', (id) => cancelVirtualTask(timerLong(id), [TASK_KIND_TIMER], target), target);
  define('clearInterval', (id) => cancelVirtualTask(timerLong(id), [TASK_KIND_TIMER], target), target);
  define('requestAnimationFrame', (callback) => scheduleVirtual(callback, 16, [], false, true, target), target);
  define('cancelAnimationFrame', (id) => cancelVirtualTask(frameHandle(id), [TASK_KIND_ANIMATION_FRAME], target), target);
}
/** Drops what a window scheduled, when its document goes away. */
export function dropTimers(owner) {
  for (const [id, task] of virtualTimers) if (task.owner === owner) {
    endTimer(id, true);
    virtualTimers.delete(id);
  }
}
