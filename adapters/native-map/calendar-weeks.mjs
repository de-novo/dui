// The weeks of a month on show: on which weekday it begins, what stands above its columns and
// which days of the months around it fill its rows. Everything counts in UTC.
import { minimalDaysOf } from "./cldr-facts.mjs";

export const DAY = 86_400_000;

const monthStart = (date) => new Date(Date.UTC(date.getUTCFullYear(), date.getUTCMonth(), 1));
const nextMonth = (date) => new Date(Date.UTC(date.getUTCFullYear(), date.getUTCMonth() + 1, 1));

/** The place of the ends of a range on the month on show. One that lies in another month is
 * before the first day or after the last one. In a month whose rows are filled up, the days
 * around it belong to no range, so one that goes on after the month ends on its last day. */
function rangeOf(selected, end, [start, next], isFilled) {
  if (!selected || !end || end < start || selected >= next) return {};
  const days = (next - start) / DAY;
  if (isFilled) return selected >= start && end >= next ? { "range-end": days - 1 } : {};
  return { ...(selected < start && { index: -1 }), ...(end >= next && { "range-end": days }) };
}

/** The numbers of the grid of days. A day outside the month on show has none. `hasRows` counts
 * the weeks of the month, and `isFilled` is a month with the days around it. */
export function daysOf({
  shown,
  selected,
  others = [],
  end,
  today,
  first,
  last,
  weekStart = 0,
  hasRows,
  isFilled,
}) {
  const [start, next] = [monthStart(shown), nextMonth(shown)];
  const place = (date) =>
    date && date >= start && date < next ? date.getUTCDate() - 1 : undefined;
  const days = (next - start) / DAY;
  const firstWeekday = (start.getUTCDay() - weekStart + 7) % 7;
  const chosen = [selected, ...others].map(place).filter((number) => number !== undefined);
  const numbers = {
    days,
    firstWeekday,
    rows: hasRows ? Math.ceil((firstWeekday + days) / 7) : undefined,
    // `index`, `index-2` and so on when several days are chosen.
    ...Object.fromEntries(chosen.map((number, at) => [at ? `index-${at + 1}` : "index", number])),
    "range-end": place(end),
    today: place(today),
    // The first and last day that can be chosen, when the month has others.
    "first-enabled": place(first) || undefined,
    "last-enabled": last && last < new Date(next - DAY) ? place(last) : undefined,
    "week-start": weekStart || undefined,
    ...rangeOf(selected, end, [start, next], isFilled),
  };
  return Object.fromEntries(Object.entries(numbers).filter(([, number]) => number !== undefined));
}

/** The first day of the month after the one on show, and the numbers of its grid: those of the
 * month on show under names of their own. */
export function following({ shown, ...values }) {
  const next = nextMonth(shown);
  const numbers = daysOf({ ...values, shown: next });
  return {
    shown: next,
    numbers: Object.fromEntries(
      Object.entries(numbers).map(([name, number]) => [`next-${name}`, number]),
    ),
  };
}

/** The names above the days: one letter, or as many as `letters` says for the language, or in
 * the form `weekday`, in capitals when the platform writes them so (`upper`). 1970 began on a
 * Thursday, so its fourth day is a Sunday. */
export function weekdayNames(start, locale, { letters = {}, weekday = "narrow", upper } = {}) {
  const count = letters[new Intl.Locale(locale).language];
  const writer = new Intl.DateTimeFormat(locale, {
    weekday: count ? "short" : weekday,
    timeZone: "UTC",
  });
  const names = Array.from({ length: 7 }, (_, day) =>
    writer.format(new Date((3 + start + day) * DAY)).slice(0, count),
  );
  return upper ? names.map((name) => name.toLocaleUpperCase(locale)) : names;
}

function weekInfoOf(locale) {
  const region = new Intl.Locale(locale);
  return region.getWeekInfo?.() ?? region.weekInfo ?? {};
}

/** The weekday a language's region begins its weeks on; 0 is Sunday. */
export function weekStartOf(locale) {
  const { firstDay } = weekInfoOf(locale);
  return firstDay === undefined ? undefined : firstDay % 7;
}

/** The first and the last day of a week of the year, as the calendar of a region counts them: the
 * first week has at least as many days of the year as the region asks for. */
export function weekOf({ weekOfYear, yearForWeekOfYear }, locale, weekStart = weekStartOf(locale)) {
  const minimalDays = minimalDaysOf(locale);
  const newYear = Date.UTC(yearForWeekOfYear, 0, 1);
  const before = (new Date(newYear).getUTCDay() - weekStart + 7) % 7;
  const first = newYear - before * DAY + (7 - before < minimalDays ? 7 * DAY : 0);
  const selected = first + (weekOfYear - 1) * 7 * DAY;
  return { selected: new Date(selected), end: new Date(selected + 6 * DAY) };
}

/** The days of the month before and of the month after that fill `weeks` rows. With `leads` a
 * month that begins on the first day of a week still comes after a week of the month before. */
export function daysAround(shown, { days, firstWeekday }, { weeks, leads }) {
  const start = monthStart(shown);
  const lead = leads && firstWeekday === 0 ? 7 : firstWeekday;
  const before = Array.from({ length: lead }, (_, at) =>
    String(new Date(start - (lead - at) * DAY).getUTCDate()),
  );
  const after = Array.from({ length: weeks * 7 - lead - days }, (_, at) => String(at + 1));
  return Object.fromEntries(Object.entries({ before, after }).filter(([, list]) => list.length));
}

/** The slot of each day of the month on show that the application decorates. */
export const decorationsOf = (shown, decorations) =>
  Object.fromEntries(
    decorations
      .filter(({ date }) => date >= monthStart(shown) && date < nextMonth(shown))
      .map(({ date, decoration }) => [`decoration-${date.getUTCDate()}`, [decoration]]),
  );
