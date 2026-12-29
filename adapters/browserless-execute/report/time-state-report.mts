// The queue and snapshots contain live JS references. Only their times
// and availability enter the document's deadline rules.
import { moments, rules } from "../worker-rules.mts";
import {
  SETTLE_QUIET_MS,
  TIME_STATE_HORIZON_MS,
  TIME_STATE_MAX_COUNT,
  executionTimeProvenance,
  executionTimeStateId,
  offeredStateTimes,
  requestedSettleState,
  requestedShownState,
  requestedTimeMs,
  settleTime,
} from "../time/time-states.mts";
import { virtualTimers } from "../time/virtual-tasks.mjs";
import { restCaptured, selectedTimeSnapshot } from "./replay-time.mts";

const labels: Readonly<Record<number, string | undefined>> = moments.labels;
type TimeChoice = {
  id: string;
  kind: string;
  timeMs: number;
  afterSettleMs: number;
  quietMs?: number;
  provenance: string;
};

export function earliestUnfinishedStateTime() {
  let pending = Infinity;
  for (const timer of virtualTimers.values()) {
    pending = rules.dui_time_pending(pending, timer.stateTime);
  }
  return pending;
}

export function offerTimeStates(incompleteFrom: number) {
  const { times, capped } = offeredStateTimes(incompleteFrom);
  const options: TimeChoice[] = [];
  const settled = settleTime;
  if (settled !== null) {
    options.push({
      id: "settle",
      kind: "settle",
      timeMs: settled,
      afterSettleMs: 0,
      quietMs: SETTLE_QUIET_MS,
      provenance: "time:settle",
    });
    for (const timeMs of times) {
      options.push({
        id: executionTimeStateId("time", timeMs),
        kind: "time",
        timeMs,
        afterSettleMs: timeMs - settled,
        provenance: executionTimeProvenance("time", timeMs),
      });
    }
  }
  return { times, capped, options };
}

type Offer = ReturnType<typeof offerTimeStates>;
export function chooseShownMoment(
  { times }: Offer,
  incompleteFrom: number,
  captureLastChange: (time: number) => void,
) {
  const moment = labels[rules.dui_time_shown(requestedShownState, restCaptured, incompleteFrom)];
  if (moment === "last-change" && settleTime !== null) {
    captureLastChange(times.at(-1) ?? settleTime);
  }
  return moment;
}

export function timeStateSelectionError(incompleteFrom: number) {
  const status = rules.dui_time_selection_error(
    requestedSettleState,
    requestedTimeMs ?? NaN,
    selectedTimeSnapshot !== null,
    incompleteFrom,
  );
  return labels[status] ?? null;
}

export function timeStateReport(
  snapshot: TimeChoice | null,
  offered: Offer,
  selectionError: string | null,
  incompleteFrom: number,
  shown: string | undefined,
) {
  const pending = rules.dui_time_unfinished(incompleteFrom);
  // Never copy the live tree or private resource objects into selection metadata.
  return {
    selection: snapshot
      ? {
          id: snapshot.id,
          kind: snapshot.kind,
          timeMs: snapshot.timeMs,
          afterSettleMs: snapshot.afterSettleMs,
          quietMs: snapshot.quietMs,
          provenance: snapshot.provenance,
        }
      : null,
    selectionError,
    shown,
    bounds: { maxStates: TIME_STATE_MAX_COUNT, horizonMs: TIME_STATE_HORIZON_MS },
    offered: offered.options,
    capped: offered.capped,
    beyondHorizon: Boolean(rules.dui_time_beyond()),
    unfinishedFromMs: Number.isNaN(pending) ? null : pending,
    unknown: labels[rules.dui_time_unknown(incompleteFrom)],
  };
}
