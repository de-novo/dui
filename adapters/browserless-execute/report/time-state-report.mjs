// Which time states are offered, which one was selected, and why one could not be.
import {
  SETTLE_QUIET_MS, TIME_STATE_HORIZON_MS, TIME_STATE_MAX_COUNT, executionTimeProvenance,
  executionTimeStateId, markTimeStateBeyondHorizon, postSettleStateTimes, requestedSettleState,
  requestedShownState, requestedTimeMs, settleTime, timeStateBeyondHorizon,
} from '../time/time-states.mjs';
import { shownMoment } from '../time/shown-time.mts';
import { virtualTimers } from '../time/virtual-tasks.mjs';
import { captureLastChange, selectedTimeSnapshot } from './time-snapshot.mjs';

// A queued task proves a deadline exists, not that we observed its result.
// A zero-delay continuation can also leave an already captured deadline
// unfinished. Retain earlier completed states and the independent horizon bit.
export function earliestUnfinishedStateTime() {
  let incompleteFrom = Infinity;
  for (const timer of virtualTimers.values()) {
    incompleteFrom = Math.min(incompleteFrom, timer.stateTime);
    if (settleTime !== null && timer.stateTime - settleTime > TIME_STATE_HORIZON_MS) {
      markTimeStateBeyondHorizon();
    }
  }
  return incompleteFrom;
}
export function offerTimeStates(incompleteFrom) {
  const sorted = [...postSettleStateTimes]
    .filter(time => time < incompleteFrom)
    .sort((a, b) => a - b);
  const times = sorted.slice(0, TIME_STATE_MAX_COUNT - 1);
  return { times, capped: sorted.length > times.length, options: timeStateOptions(times) };
}
/** Chooses the shown moment when it is asked for. */
export function chooseShownMoment({ times, capped }, incompleteFrom) {
  if (!requestedShownState || settleTime === null) return undefined;
  const moment = shownMoment({ capped, beyondHorizon: timeStateBeyondHorizon, incompleteFrom });
  if (moment === 'last-change') captureLastChange(times.at(-1) ?? settleTime);
  return moment;
}
function timeStateOptions(offeredTimes) {
  if (settleTime === null) return [];
  return [
    {
      id: 'settle',
      kind: 'settle',
      timeMs: settleTime,
      afterSettleMs: 0,
      quietMs: SETTLE_QUIET_MS,
      provenance: 'time:settle',
    },
    ...offeredTimes.map((timeMs) => ({
      id: executionTimeStateId('time', timeMs),
      kind: 'time',
      timeMs,
      afterSettleMs: timeMs - settleTime,
      provenance: executionTimeProvenance('time', timeMs),
    })),
  ];
}
export function timeStateSelectionError(offeredTimes) {
  if (requestedSettleState) {
    if (settleTime === null) return 'screen-never-settled';
    return selectedTimeSnapshot ? null : 'settled-state-not-captured';
  }
  if (requestedTimeMs === null) return null;
  if (settleTime === null) return 'screen-never-settled';
  if (requestedTimeMs < settleTime) return 'time-before-settle';
  if (requestedTimeMs > settleTime) {
    if (requestedTimeMs - settleTime > TIME_STATE_HORIZON_MS) return 'beyond-virtual-horizon';
    if (!offeredTimes.includes(requestedTimeMs)) return 'not-an-offered-due-time';
  }
  return selectedTimeSnapshot ? null : 'time-state-not-captured';
}
export function timeStateReport(snapshot, offered, selectionError, incompleteFrom, shown) {
  // Work left inside the horizon was due before the bounded drain stopped. The
  // combined document may lack its effects, and those values carry no
  // time-dependent mark. Work only past the horizon is the explicit horizon limit.
  const unfinishedFromMs = settleTime !== null && Number.isFinite(incompleteFrom) &&
    incompleteFrom - settleTime <= TIME_STATE_HORIZON_MS
    ? incompleteFrom
    : null;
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
    beyondHorizon: timeStateBeyondHorizon,
    unfinishedFromMs,
    unknown: offered.capped || timeStateBeyondHorizon
      ? 'time-states-beyond-the-count-or-horizon-bound-are-unknown'
      : unfinishedFromMs !== null ? 'unfinished-timer-deadlines-are-unknown' : undefined,
  };
}
