// Only the host owns JS timers and callback handles. The schedule is bound
// privately before the worker removes the plan from application inputs.
import { state } from "../host/artifacts.mjs";
import { rules } from "../worker-rules.mts";
import { virtualNow } from "./instant-host.mts";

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
for (const t of plan?.tasks ?? []) {
  rules.dui_delivery_declare(t.source, t.channel, t.token, t.index, t.kind, t.delay);
}

export function claim(source: "fetch" | "event-source" | "web-socket", path: string) {
  if (!plan) return;
  const type = plan.sources.indexOf(source);
  const id = rules.dui_delivery_claim(type, plan.paths.indexOf(path) + 1, virtualNow());
  if (!id) return;
  return plan.tasks.filter((t) => t.channel === id);
}

export function deliver(t: Task) {
  if (rules.dui_delivery_finish(t.source, t.channel, t.index, virtualNow(), false)) return t.signal;
}

export function cancel(t: Task) {
  return rules.dui_delivery_finish(t.source, t.channel, t.index, virtualNow(), true);
}

export function observeTimer(id: number, repeat: boolean, delay: number) {
  if (plan && id) rules.dui_delivery_timer(id, repeat, virtualNow(), delay);
}
export function endTimer(id: number, cancelled: boolean) {
  if (plan) rules.dui_delivery_finish(0, id, 0, virtualNow(), cancelled);
}
export function nextDeliveries() {
  if (plan) rules.dui_delivery_advance();
}

export function readDeliveries() {
  if (!plan) return;
  const count = rules.dui_delivery_snapshot();
  if (count < 0) throw new RangeError("scheduled delivery limit or order");
  const events = [];
  const pending = [];
  for (let i = 0; i < count; i++) {
    const field = (n: number) => rules.dui_delivery_read(i, n);
    const due = field(4);
    const task = {
      source: plan.sources[field(0)],
      channel: field(1),
      index: field(2),
      kind: plan.kinds[field(3)],
      dueMs: due < 0 ? undefined : due,
    };
    const sequence = field(5);
    if (sequence) events.push({ sequence, timeMs: field(6), cancelled: Boolean(field(7)), task });
    else pending.push(task);
  }
  return { events, pending };
}
