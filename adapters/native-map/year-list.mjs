// The years a list of years shows: rows of a few columns, as rules/input/calendar-formats.v1.json
// says for the platform (`years`).

/** The texts and numbers of a list from the year of `first` to that of `last`. A short list has
 * `least` entries, with as many years that cannot be chosen before as after its own. A longer
 * one stands open so that the year of `selected` is in the row `above` others lead to. `written`
 * gives the text of a year. */
export function yearsOf({ columns, least, above }, { first, last, selected, today }, written = String) {
  if (!first || !last || last < first) return;
  const [from, to] = [first.getUTCFullYear(), last.getUTCFullYear()];
  const count = to - from + 1;
  const before = Math.max(0, Math.floor((least - count) / 2));
  const chosen = (selected ?? today)?.getUTCFullYear() ?? from;
  const row = count < least ? 0 : Math.max(0, Math.floor((chosen - from) / columns) - above);
  const start = from - before + row * columns;
  const length = Math.max(least, count) - row * columns;
  const place = (year) => (year >= start && year < start + length ? year - start : undefined);
  const numbers = {
    index: place(selected?.getUTCFullYear()),
    today: place(today?.getUTCFullYear()),
    "first-enabled": place(from) || undefined,
    "last-enabled": to < start + length - 1 ? place(to) : undefined,
  };
  return {
    slots: { years: Array.from({ length }, (_, at) => written(start + at)) },
    numbers: Object.fromEntries(Object.entries(numbers).filter(([, number]) => number !== undefined)),
  };
}
