// The weeks of a month on show: on which weekday it begins, what stands above its columns and
// which days of the months around it fill its rows. Everything counts in UTC.
import { prepare, instant } from "./calendar-rust.mjs";
import { minimalDaysOf } from "./cldr-facts.mjs";

export const DAY = 86_400_000;

const monthStart = (date) => new Date(Date.UTC(date.getUTCFullYear(), date.getUTCMonth(), 1));
const nextMonth = (date) => new Date(Date.UTC(date.getUTCFullYear(), date.getUTCMonth() + 1, 1));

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
  const start = monthStart(shown);
  return prepare("days", {
    start: instant(start), next: instant(nextMonth(shown)), weekday: start.getUTCDay(),
    selected: instant(selected), others: others.map(instant), end: instant(end),
    today: instant(today), first: instant(first), last: instant(last), weekStart,
    hasRows: Boolean(hasRows), isFilled: Boolean(isFilled),
  });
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
  const week = prepare("week", {
    newYear, weekday: new Date(newYear).getUTCDay(), weekStart, minimalDays, weekOfYear,
  });
  return { selected: new Date(week?.selected), end: new Date(week?.end) };
}

/** The days of the month before and of the month after that fill `weeks` rows. With `leads` a
 * month that begins on the first day of a week still comes after a week of the month before. */
export function daysAround(shown, { days, firstWeekday }, { weeks, leads }) {
  const previous = new Date(instant(monthStart(shown)) - DAY).getUTCDate();
  return prepare("around", { days, firstWeekday, weeks, leads: Boolean(leads), previous });
}

/** The slot of each day of the month on show that the application decorates. */
export function decorationsOf(shown, decorations) {
  const positions = prepare("decorations", {
    start: instant(monthStart(shown)), next: instant(nextMonth(shown)),
    dates: decorations.map(({ date }) => instant(date)),
  });
  return Object.fromEntries(Object.entries(positions).map(([slot, at]) => [slot, [decorations[at].decoration]]));
}
