// Runs the virtual task queue until it is empty or reaches a bound.
import { recordThrown } from '../host/error-handles.mts';
import { runWithWorker } from '../dedicated/rejections.mts';
import { window } from '../host/sandbox.mjs';
import { hostTaskBoundary } from '../host/task-boundary.mjs';
import { captureRequestedTimeSnapshot, captureRest } from '../report/time-snapshot.mjs';
import { advanceVirtualTime, lastMutationTime, virtualNow } from './instant-host.mts';
import { endTimer } from './delivery-host.mts';
import { runFocusFixups } from './focus-host.mts';
import { attributeTimeMutations, timeObserver, timeObserverOptions } from '../document/mutation-handles.mts';
import {
  SETTLE_QUIET_MS, beyondHorizon, markTimeStateBeyondHorizon, notePostSettleTime, settleAfterQuiet, settleTime,
} from './time-states.mts';
import {
  MAX_DISTANT_TIMER_DEPTH, beginVirtualTask, chooseVirtualTask, endVirtualTask,
  runningCallbackStateTime, virtualTimers,
} from './virtual-tasks.mjs';

export async function drainVirtualTimers(maxRecurringCallbacks = 512, maxCallbacks = 8192) {
  let fired = 0;
  let recurringFired = 0;
  // Recurring work (intervals, animation-frame loops, timers that reschedule their
  // own callback) can keep the virtual event loop nonempty forever, so it has a
  // tight bound. Finite one-shot work must be allowed to finish before the
  // document can settle; only a much larger backstop bounds one-shot chains that
  // never end. Reaching a bound only stops the pass: each step still runs the
  // earliest due timer, so work is never reordered, and the timers left over are
  // reported as `remaining`.
  // The first virtual callback is a new task too: application work already queued
  // by the preceding task finishes its microtask checkpoint before it is chosen.
  await hostTaskBoundary();
  while (virtualTimers.size && recurringFired < maxRecurringCallbacks && fired < maxCallbacks) {
    const chosen = chooseVirtualTask();
    if (!chosen) break;
    // Leave the earliest unbounded continuation pending across passes.
    // Skipping it would execute later tasks out of order.
    if (chosen.timer.distantTimerDepth >= MAX_DISTANT_TIMER_DEPTH) {
      markTimeStateBeyondHorizon();
      break;
    }
    if (runFocusFixups(chosen.timer.time)) {
      // Its event handlers may have scheduled or cancelled work. A page that takes the focus
      // back each time has the bound of recurring work.
      fired += 1;
      recurringFired += 1;
      await hostTaskBoundary();
      continue;
    }
    virtualTimers.delete(chosen.id);
    if (settleTime === null && chosen.timer.time - lastMutationTime() >= SETTLE_QUIET_MS) {
      settleAfterQuiet();
      await captureRequestedTimeSnapshot('settle', settleTime);
    }
    if (beyondHorizon(chosen.timer.stateTime)) await captureRest();
    advanceVirtualTime(chosen.timer.time);
    if (chosen.timer.repeat) {
      // The active firing and any zero-delay continuations still own the
      // current deadline. clearInterval inside the callback cancels this copy.
      const time = virtualNow() + chosen.timer.interval;
      virtualTimers.set(chosen.id, { ...chosen.timer, time, stateTime: time });
    }
    fired += 1;
    if (chosen.timer.recurring) recurringFired += 1;
    endTimer(chosen.id, false);
    beginVirtualTask(chosen.timer);
    timeObserver.observe(window.document, timeObserverOptions);
    const { callback, args, owner, animationFrame } = chosen.timer;
    try {
      const result = runWithWorker(owner, () => Reflect.apply(callback, owner, animationFrame ? [virtualNow()] : args));
      // A trusted dispatcher can span several listener checkpoints. A
      // promise returned by application code never holds the task open.
      if (chosen.timer.hostCompletion) await result;
    } catch (error) {
      recordThrown(error, { type: 'timer-error' }, owner);
    }
    await hostTaskBoundary();
    attributeTimeMutations(timeObserver.takeRecords());
    timeObserver.disconnect();
    if (!chosen.timer.scrollFrame && !chosen.timer.sweepInduced && settleTime !== null && runningCallbackStateTime > settleTime) {
      notePostSettleTime(runningCallbackStateTime);
      await captureRequestedTimeSnapshot('time', runningCallbackStateTime);
    }
    endVirtualTask();
  }
  if (virtualTimers.size === 0) runFocusFixups(Infinity);
  if (virtualTimers.size === 0 && settleTime === null) {
    settleAfterQuiet();
    await captureRequestedTimeSnapshot('settle', settleTime);
  }
  return { fired, recurringFired, remaining: virtualTimers.size, virtualNow: virtualNow() };
}
