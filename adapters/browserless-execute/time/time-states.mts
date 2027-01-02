// Bind the chosen input and live document clock to this worker's Rust rules.
// Reset the exported handle with the underlying choices on every replay step.
import { state } from "../host/artifacts.mjs";
import { moments, rules } from "../worker-rules.mts";
import { lastMutationTime } from "./instant-host.mts";

export const SETTLE_QUIET_MS = moments.quiet;
export const TIME_STATE_MAX_COUNT = moments.max;
export const TIME_STATE_HORIZON_MS = moments.horizon;
export let settleTime: number | null = null;

export function settleAgain(opening = false) {
  rules.dui_time_reset(opening);
  settleTime = null;
}
export function settleAfterQuiet() {
  settleTime = rules.dui_time_settle(lastMutationTime());
}

const requested = state.executionTime as { selection?: unknown; timeMs?: unknown } | undefined;
export const requestedSettleState = requested?.selection === "settle";
export const requestedShownState = requested?.selection === "shown";
const when = rules.dui_time_request(
  requested?.selection === "time" ? Number(requested.timeMs) : NaN,
);
rules.dui_time_picture(requestedShownState);
export const requestedTimeMs = Number.isNaN(when) ? null : when;

export function offeredStateTimes(incompleteFrom: number) {
  return {
    times: Array.from({ length: rules.dui_time_count(incompleteFrom) }, (_, index) =>
      rules.dui_time_choice(index, incompleteFrom),
    ),
    capped: Boolean(rules.dui_time_capped(incompleteFrom)),
  };
}

export const markTimeStateBeyondHorizon = rules.dui_time_exceeded;
export const notePostSettleTime = rules.dui_time_observe;
export function beyondHorizon(time: number) {
  return Boolean(rules.dui_time_distant(time));
}

// Format the original JS numeric value in the document report.
export function executionTimeStateId(kind: string, timeMs: number) {
  return kind === "settle" ? "settle" : `t${timeMs}`;
}
export function executionTimeProvenance(kind: string, timeMs: number) {
  return `time:${executionTimeStateId(kind, timeMs)}`;
}
