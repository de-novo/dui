// Transfer live virtual-clock observations to the Rust worker rules.
import { putNumbers, rules } from "../worker-rules.mts";

export interface FinishedWork {
  beyondHorizon: boolean;
  /** Infinity when no scheduled work is left. */
  incompleteFrom: number;
}

export type ShownMoment = "last-change" | "rest" | "settled";

export function shownMoment({ beyondHorizon, incompleteFrom }: FinishedWork): ShownMoment {
  return rules.dui_complete(beyondHorizon, incompleteFrom) ? "last-change" : "settled";
}

export function boundedDeadlines(sorted: readonly number[], limit: number, work: FinishedWork) {
  const times = sorted.slice(0, limit);
  const last = rules.dui_last(sorted.length, limit, work.beyondHorizon, work.incompleteFrom);
  if (last >= 0) times[times.length - 1] = sorted[last]!;
  return { times, capped: times.length < sorted.length };
}

export function restingChange(
  changes: readonly number[],
  settled: number,
  horizonMs: number,
): number | undefined {
  const time = rules.dui_rest(putNumbers(changes), settled, horizonMs);
  return Number.isFinite(time) ? time : undefined;
}
