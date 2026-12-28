// When the document settles and which later virtual times are offered as states.
import { state } from '../host/artifacts.mjs';
import { lastMutationTime } from './instant-host.mts';
import { boundedDeadlines } from './shown-time.mts';

// The screen is settled once the document has been quiet for SETTLE_QUIET_MS of virtual
// time. A timer still pending at that moment changes the document at a time a reader may
// or may not have reached (an auto-hide delay, a carousel interval). That due time is an
// execution-state dimension: the default output is the combined final document with
// time-dependent unknowns, and a bounded set of exact virtual times is offered with
// `time:` provenance.
export const SETTLE_QUIET_MS = 500;
// Time-state work is bounded twice: by the number of offered states (including settle)
// and by the virtual horizon after settle. Anything past either bound is explicit
// unknown metadata rather than a guessed screen.
export const TIME_STATE_MAX_COUNT = 8;
export const TIME_STATE_HORIZON_MS = 10000;
export let settleTime = null;
/** A followed document settles again after each change of its server. */
export function settleAgain() {
  settleTime = null;
  postSettleStateTimes.clear();
  timeStateBeyondHorizon = false;
}
export function settleAfterQuiet() {
  settleTime = lastMutationTime() + SETTLE_QUIET_MS;
}
const requestedExecutionTime = state.executionTime && typeof state.executionTime === 'object' ? state.executionTime : { selection: 'combined' };
export const requestedSettleState = requestedExecutionTime.selection === 'settle';
// The moment `shown-time.mts` chooses, known only when the run has ended.
export const requestedShownState = requestedExecutionTime.selection === 'shown';
export const requestedTimeMs = (() => {
  if (requestedExecutionTime.selection !== 'time') return null;
  const value = Number(requestedExecutionTime.timeMs);
  return Number.isFinite(value) && value >= 0 ? Math.round(value) : null;
})();
export const postSettleStateTimes = new Set();
/** The times offered after settle, of those before unfinished work. */
export function offeredStateTimes(incompleteFrom) {
  const sorted = [...postSettleStateTimes]
    .filter(time => time < incompleteFrom)
    .sort((a, b) => a - b);
  return boundedDeadlines(sorted, TIME_STATE_MAX_COUNT - 1, {
    beyondHorizon: timeStateBeyondHorizon, incompleteFrom,
  });
}
export let timeStateBeyondHorizon = false;
export function markTimeStateBeyondHorizon() {
  timeStateBeyondHorizon = true;
}
/** Whether a time is later than the times that are offered as states. */
export function beyondHorizon(stateTime) {
  return settleTime !== null && stateTime - settleTime > TIME_STATE_HORIZON_MS;
}
export function notePostSettleTime(stateTime) {
  if (settleTime === null || typeof stateTime !== 'number' || stateTime <= settleTime) return;
  if (beyondHorizon(stateTime)) {
    markTimeStateBeyondHorizon();
    return;
  }
  postSettleStateTimes.add(stateTime);
}

export function executionTimeStateId(kind, timeMs) {
  return kind === 'settle' ? 'settle' : `t${timeMs}`;
}
export function executionTimeProvenance(kind, timeMs) {
  return kind === 'settle' ? 'time:settle' : `time:t${timeMs}`;
}
