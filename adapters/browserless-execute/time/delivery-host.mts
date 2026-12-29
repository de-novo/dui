// Retain the live delivery callbacks, worker realms and DOM observers here.
// The Rust driver selects each effect before yielding control to this realm.
import { state } from "../host/artifacts.mjs";
import { recordThrown } from "../host/error-handles.mts";
import { runWithWorker } from "../dedicated/rejections.mts";
import { window } from "../host/sandbox.mjs";
import { hostTaskBoundary } from "../host/task-boundary.mjs";
import { readUnits, rules, tasks } from "../worker-rules.mts";
import { virtualNow } from "./instant-host.mts";
import { runFocusFixup } from "./focus-host.mts";
import {
  attributeTimeMutations,
  timeObserver,
  timeObserverOptions,
} from "../document/mutation-handles.mts";
import { settleAfterQuiet, settleTime } from "./time-states.mts";
import {
  detachTask,
  enterCallback,
  enterTask,
  leaveTask,
  readTaskPriorities,
} from "./timer-arguments.mts";

type Task = {
  source: number;
  channel: number;
  signal: "open" | "message" | "error" | "close" | "response";
  state: number;
  token: number;
  index: number;
  kind: number;
  delay: number;
  data?: string;
};
type Schedule = { paths: string[]; sources: string[]; kinds: string[]; tasks: Task[] };
const plan = (state._duiReplay as { schedule?: Schedule } | undefined)?.schedule;
export const scheduled = Boolean(plan);
rules.dui_task_journal(scheduled);
for (const t of plan?.tasks ?? []) {
  rules.dui_delivery_declare(t.source, t.channel, t.token, t.index, t.kind, t.delay);
}

export function claim(source: "fetch" | "event-source" | "web-socket", path: string) {
  if (!plan) return;
  const type = plan.sources.indexOf(source);
  const size = rules.dui_delivery_claim(type, plan.paths.indexOf(path) + 1, virtualNow());
  if (size < 0) throw new RangeError("scheduled delivery allocation");
  if (!size) return;
  const indices: number[] = JSON.parse(readUnits(rules.dui_utf16(size), size));
  const { tasks } = plan;
  return indices.map((i) => tasks[i]);
}

export function deliver(t: Task) {
  if (rules.dui_delivery_finish(t.source, t.channel, t.index, virtualNow(), false)) return t.signal;
}

export function cancel(t: Task) {
  return rules.dui_delivery_finish(t.source, t.channel, t.index, virtualNow(), true);
}

export function nextDeliveries() {
  if (plan) rules.dui_delivery_advance();
}

export function readDeliveries() {
  if (!plan) return;
  const size = rules.dui_delivery_snapshot();
  if (size < 0) throw new RangeError("scheduled delivery limit or order");
  return JSON.parse(readUnits(rules.dui_utf16(size), size));
}

type Capture = (kind: "settle" | "time", at: number | null) => Promise<void>;
const effect = tasks.effects;
export async function deliverTimers(
  capture: Capture,
  rest: () => Promise<void>,
  recurring = tasks.recurring,
  limit = tasks.callbacks,
) {
  let command = rules.dui_task_begin(recurring, limit);
  try {
    while (command !== effect.DONE) {
      switch (command) {
        case effect.CHECKPOINT:
          await hostTaskBoundary();
          break;
        case effect.PRIORITIES:
          readTaskPriorities();
          break;
        case effect.FOCUS:
          enterCallback(runFocusFixup);
          timeObserver.observe(window.document, timeObserverOptions);
          runFocusFixup(rules.dui_task_id());
          break;
        case effect.DETACH:
          detachTask();
          break;
        case effect.SETTLE:
          settleAfterQuiet();
          await capture("settle", settleTime);
          break;
        case effect.REST:
          await rest();
          break;
        case effect.CALL: {
          const {
            callback,
            options: { owner, args },
          } = enterTask();
          timeObserver.observe(window.document, timeObserverOptions);
          try {
            const result = runWithWorker(owner, () =>
              Reflect.apply(
                callback,
                owner,
                rules.dui_task_frame() ? [virtualNow()] : (args ?? []),
              ),
            );
            if (rules.dui_task_wait()) await result;
          } catch (error) {
            recordThrown(error, { type: "timer-error" }, owner);
          }
          break;
        }
        case effect.OBSERVE:
          attributeTimeMutations(timeObserver.takeRecords());
          timeObserver.disconnect();
          break;
        case effect.TIME:
          await capture("time", rules.dui_task_value());
          break;
        case effect.RELEASE:
          leaveTask();
          break;
        default:
          throw new Error("unknown timer host effect");
      }
      command = rules.dui_task_resume();
    }
    const size = rules.dui_task_report();
    return JSON.parse(readUnits(rules.dui_utf16(size), size));
  } catch (error) {
    timeObserver.disconnect();
    leaveTask();
    rules.dui_task_abort();
    throw error;
  }
}
