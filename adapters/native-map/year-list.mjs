// The years a list of years shows: rows of a few columns, as rules/input/calendar-formats.v1.json
// says for the platform (`years`).

import { instant, prepare, yearOf } from "./calendar-rust.mjs";

/** The texts and numbers of a list from the year of `first` to that of `last`. A short list has
 * `least` entries, with as many years that cannot be chosen before as after its own. A longer
 * one stands open so that the year of `selected` is in the row `above` others lead to. `written`
 * gives the text of a year. */
export function yearsOf({ columns, least, above }, { first, last, selected, today }, written = String) {
  const window = prepare("years", {
    columns, least, above, first: instant(first), last: instant(last),
    from: yearOf(first), to: yearOf(last), selected: yearOf(selected), today: yearOf(today),
  });
  if (!window) return;
  const { start, length, numbers } = window;
  return { slots: { years: Array.from({ length }, (_, at) => written(start + at)) }, numbers };
}
