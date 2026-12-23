// The weeks of a month on show: on which weekday it begins, what stands above its columns and
// which days of the months around it fill its rows. Everything counts in UTC.
export const DAY = 86_400_000;

const monthStart = (date) => new Date(Date.UTC(date.getUTCFullYear(), date.getUTCMonth(), 1));
const nextMonth = (date) => new Date(Date.UTC(date.getUTCFullYear(), date.getUTCMonth() + 1, 1));

/** The numbers of the grid of days. A day outside the month on show has none, except the end
 * of a range that goes on after a month whose rows are filled up. */
export function daysOf({ shown, selected, end, today, first, last, weekStart = 0, isFilled }) {
  const [start, next] = [monthStart(shown), nextMonth(shown)];
  const place = (date) => (date && date >= start && date < next ? date.getUTCDate() - 1 : undefined);
  const days = (next - start) / DAY;
  const numbers = {
    days,
    firstWeekday: (start.getUTCDay() - weekStart + 7) % 7,
    index: place(selected),
    "range-end": isFilled && place(selected) !== undefined && end >= next ? days - 1 : place(end),
    today: place(today),
    // The first and last day that can be chosen, when the month has others.
    "first-enabled": place(first) || undefined,
    "last-enabled": last && last < new Date(next - DAY) ? place(last) : undefined,
    "week-start": weekStart || undefined,
  };
  return Object.fromEntries(Object.entries(numbers).filter(([, number]) => number !== undefined));
}

/** The names above the days: one letter, or as many as `letters` says for the language. 1970
 * began on a Thursday, so its fourth day is a Sunday. */
export function weekdayNames(start, locale, { letters = {} } = {}) {
  const count = letters[new Intl.Locale(locale).language];
  const writer = new Intl.DateTimeFormat(locale, { weekday: count ? "short" : "narrow", timeZone: "UTC" });
  return Array.from({ length: 7 }, (_, day) => writer.format(new Date((3 + start + day) * DAY)).slice(0, count));
}

/** The weekday a language's region begins its weeks on; 0 is Sunday. */
export function weekStartOf(locale) {
  const region = new Intl.Locale(locale);
  const { firstDay } = region.getWeekInfo?.() ?? region.weekInfo ?? {};
  return firstDay === undefined ? undefined : firstDay % 7;
}

/** The days of the month before and of the month after that fill `weeks` rows. */
export function daysAround(shown, { days, firstWeekday }, weeks) {
  const start = monthStart(shown);
  const before = Array.from({ length: firstWeekday }, (_, at) => String(new Date(start - (firstWeekday - at) * DAY).getUTCDate()));
  const after = Array.from({ length: weeks * 7 - firstWeekday - days }, (_, at) => String(at + 1));
  return Object.fromEntries(Object.entries({ before, after }).filter(([, list]) => list.length));
}
