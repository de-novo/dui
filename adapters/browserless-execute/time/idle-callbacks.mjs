// Idle callbacks with a deterministic idle period.
import { define } from '../host/sandbox.mjs';
import { virtualNow } from './instant-host.mts';
import {
  ensureSchedulerContinuationTracking, runningSchedulerState, setRunningSchedulerState,
} from './scheduler.mjs';
import {
  IDLE_PERIOD_CAP_MS, TASK_KIND_IDLE, TASK_KIND_IDLE_TIMEOUT, TASK_PRIORITY_BACKGROUND,
  enqueueVirtualTask, virtualTimers,
} from './virtual-tasks.mjs';

// Idle callbacks use the same virtual clock. The deterministic idle-period
// policy above is deliberately conservative: short gaps before already queued
// work stay busy. A timeout does not by itself prevent a normal idle period,
// but it caps that period's deadline and remains a hard virtual-time bound.
const idleCallbackHandles = new Map();
class SandboxIdleDeadline {
  constructor(deadline, didTimeout) {
    this._deadline = deadline;
    this._didTimeout = didTimeout;
  }
  timeRemaining() {
    return Math.max(0, this._deadline - virtualNow());
  }
  get didTimeout() {
    return this._didTimeout;
  }
}
function finishIdleHandle(handle) {
  handle.finished = true;
  idleCallbackHandles.delete(handle.idleId);
  if (handle.timeoutId !== null) virtualTimers.delete(handle.timeoutId);
}
function runIdleCallback(handle, deadline) {
  if (handle.finished || handle.cancelled) return;
  finishIdleHandle(handle);
  // Idle callbacks run with background scheduling state, so a scheduler.yield()
  // continuation posted directly by one is a background continuation.
  const previousSchedulerState = runningSchedulerState;
  setRunningSchedulerState({ prioritySource: 'background', abortSource: null });
  try {
    handle.callback(deadline);
  } finally {
    setRunningSchedulerState(previousSchedulerState);
  }
}
function sandboxRequestIdleCallback(callback, options = {}) {
  ensureSchedulerContinuationTracking();
  if (typeof callback !== 'function') {
    throw new TypeError("Failed to execute 'requestIdleCallback' on 'Window': parameter 1 is not of type 'Function'.");
  }
  const timeout = options?.timeout === undefined ? null : Number(options.timeout);
  if (timeout !== null && (!Number.isFinite(timeout) || timeout < 0)) {
    throw new TypeError("Failed to execute 'requestIdleCallback' on 'Window': The provided timeout is invalid.");
  }
  const handle = {
    callback,
    idleId: null,
    timeoutId: null,
    cancelled: false,
    finished: false,
  };
  handle.idleId = enqueueVirtualTask(() => {
    if (handle.cancelled || handle.finished) return;
    const nextDeadlineTime = earliestIdleDeadlineTaskTime();
    const deadline = Math.min(virtualNow() + IDLE_PERIOD_CAP_MS, nextDeadlineTime);
    runIdleCallback(handle, new SandboxIdleDeadline(deadline, false));
  }, {
    kind: TASK_KIND_IDLE,
    priority: -1,
    idleBlocks: false,
  });
  idleCallbackHandles.set(handle.idleId, handle);
  if (timeout !== null && timeout > 0) {
    handle.timeoutId = enqueueVirtualTask(() => {
      if (handle.cancelled || handle.finished) return;
      virtualTimers.delete(handle.idleId);
      runIdleCallback(handle, new SandboxIdleDeadline(virtualNow(), true));
    }, {
      kind: TASK_KIND_IDLE_TIMEOUT,
      delay: timeout,
      priority: TASK_PRIORITY_BACKGROUND,
      idleBlocks: false,
    });
  }
  return handle.idleId;
}
function sandboxCancelIdleCallback(id) {
  const handle = idleCallbackHandles.get(Number(id));
  if (!handle || handle.finished) return;
  handle.cancelled = true;
  idleCallbackHandles.delete(handle.idleId);
  virtualTimers.delete(handle.idleId);
  if (handle.timeoutId !== null) virtualTimers.delete(handle.timeoutId);
}
export function installIdleCallbacks() {
  Object.defineProperty(SandboxIdleDeadline.prototype, Symbol.toStringTag, { value: 'IdleDeadline', configurable: true });
  define('requestIdleCallback', sandboxRequestIdleCallback);
  define('cancelIdleCallback', sandboxCancelIdleCallback);
  define('IdleDeadline', SandboxIdleDeadline);
}

function earliestIdleDeadlineTaskTime() {
  let earliest = Infinity;
  for (const task of virtualTimers.values()) {
    if (task.kind === TASK_KIND_IDLE) continue;
    earliest = Math.min(earliest, task.time);
  }
  return earliest;
}
