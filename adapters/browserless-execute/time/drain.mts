// The queue returns one handle at a time. A focus change, a listener or
// its microtask checkpoint can cancel or reprioritize the next callback.
import { recordThrown } from "../host/error-handles.mts";
import { runWithWorker } from "../dedicated/rejections.mts";
import { window } from "../host/sandbox.mjs";
import { hostTaskBoundary } from "../host/task-boundary.mjs";
import { captureRequestedTimeSnapshot, captureRest } from "../report/time-snapshot.mjs";
import { rules, tasks } from "../worker-rules.mts";
import { virtualNow } from "./instant-host.mts";
import { runFocusFixups } from "./focus-host.mts";
import {
  attributeTimeMutations,
  timeObserver,
  timeObserverOptions,
} from "../document/mutation-handles.mts";
import { notePostSettleTime, settleAfterQuiet, settleTime } from "./time-states.mts";
import {
  beginVirtualTask,
  endVirtualTask,
  nextTask,
  pendingTasks,
  takeTask,
} from "./virtual-tasks.mts";

export async function drainVirtualTimers(
  maxRecurringCallbacks = tasks.recurring,
  maxCallbacks = tasks.callbacks,
) {
  await hostTaskBoundary();
  rules.dui_task_pass(maxRecurringCallbacks, maxCallbacks);
  for (let id = nextTask(); id; id = nextTask()) {
    if (runFocusFixups(rules.dui_task_due(id))) {
      rules.dui_task_focus_fixup();
      await hostTaskBoundary();
      continue;
    }
    const handle = takeTask(id);
    if (rules.dui_task_take(id)) {
      settleAfterQuiet();
      await captureRequestedTimeSnapshot("settle", settleTime);
    }
    if (rules.dui_task_capture_rest()) await captureRest();
    beginVirtualTask(id, handle);
    const { owner, animationFrame, args, hostCompletion } = handle.options;
    try {
      timeObserver.observe(window.document, timeObserverOptions);
      try {
        const result = runWithWorker(owner, () =>
          Reflect.apply(handle.callback, owner, animationFrame ? [virtualNow()] : (args ?? [])),
        );
        // Only trusted dispatchers span checkpoints. Never hold the task open
        // for a promise returned by the application.
        if (hostCompletion === true) await result;
      } catch (error) {
        recordThrown(error, { type: "timer-error" }, owner);
      }
      await hostTaskBoundary();
      attributeTimeMutations(timeObserver.takeRecords());
      timeObserver.disconnect();
      const time = rules.dui_task_observation();
      if (!Number.isNaN(time)) {
        notePostSettleTime(time);
        await captureRequestedTimeSnapshot("time", time);
      }
    } finally {
      endVirtualTask();
    }
  }
  if (!pendingTasks()) runFocusFixups(Infinity);
  if (!pendingTasks() && settleTime === null) {
    settleAfterQuiet();
    await captureRequestedTimeSnapshot("settle", settleTime);
  }
  return {
    fired: rules.dui_task_fired(),
    recurringFired: rules.dui_task_recurring(),
    remaining: pendingTasks(),
    virtualNow: virtualNow(),
  };
}
