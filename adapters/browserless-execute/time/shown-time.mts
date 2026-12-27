// Which moment of a page a developer sees first.

export interface FinishedWork {
  /** Work is due after the last time that is looked at, such as an interval that never ends. */
  beyondHorizon: boolean;
  /** The earliest work that the run did not finish; `Infinity` when nothing is left. */
  incompleteFrom: number;
}

export type ShownMoment = "last-change" | "rest" | "settled";

/**
 * A page whose work ends is shown after its last change: that is how it stays on the screen. A
 * page that goes on changing has no last change and is shown as it stood when it settled.
 */
export function shownMoment({ beyondHorizon, incompleteFrom }: FinishedWork): ShownMoment {
  return beyondHorizon || incompleteFrom !== Infinity ? "settled" : "last-change";
}

/**
 * The offer limit bounds the number of selectable deadlines, not the task
 * drain. Reserve the last slot for a completed finite run's final deadline
 * so a loading state cannot hide its result. Keep the gap explicit.
 */
export function boundedDeadlines(sorted: readonly number[], limit: number, work: FinishedWork) {
  const times = sorted.slice(0, limit);
  const capped = times.length < sorted.length;
  if (capped && times.length && shownMoment(work) === "last-change") {
    times[times.length - 1] = sorted[sorted.length - 1]!;
  }
  return { times, capped };
}

/**
 * The change after which a page rests although later work is due, such as a check once a minute:
 * the last one inside the horizon, when the page then stays the same for longer than it ever did
 * between two changes before. Work that repeats inside the horizon never leaves a longest pause
 * at the end, so a page that goes on changing has none.
 */
export function restingChange(
  changes: readonly number[],
  settled: number,
  horizonMs: number,
): number | undefined {
  let previous = settled;
  let longest = 0;
  for (const change of changes) {
    longest = Math.max(longest, change - previous);
    previous = change;
  }
  return changes.length && settled + horizonMs - previous > longest ? previous : undefined;
}
