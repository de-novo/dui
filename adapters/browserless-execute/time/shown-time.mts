// Which moment of a page a developer sees first.

export interface FinishedWork {
  /** More finished times than are offered. */
  capped: boolean;
  /** Work is due after the last time that is looked at, such as an interval that never ends. */
  beyondHorizon: boolean;
  /** The earliest work that the run did not finish; `Infinity` when nothing is left. */
  incompleteFrom: number;
}

export type ShownMoment = 'last-change' | 'settled';

/**
 * A page whose work ends is shown after its last change: that is how it stays on the screen. A
 * page that goes on changing has no last change and is shown as it stood when it settled.
 */
export function shownMoment({ capped, beyondHorizon, incompleteFrom }: FinishedWork): ShownMoment {
  return capped || beyondHorizon || Number.isFinite(incompleteFrom) ? 'settled' : 'last-change';
}
