import { call } from "./rust.mts";

export const prepare = (calendar: string, value: unknown) => call({ calendar, value }) ?? undefined;
export const instant = (date?: Date) => date?.getTime();
export const yearOf = (date?: Date) => date?.getUTCFullYear();

// Intl formatters own ICU data in V8. Reuse an explicitly zoned formatter
// across calls. Leave the local zone and dynamic locale lists to Intl.
const writers = new Map<string, Intl.DateTimeFormat>();
export function zonedWriter(locale: string, options: Intl.DateTimeFormatOptions = {}) {
  if (typeof locale !== "string" || typeof options.timeZone !== "string")
    return new Intl.DateTimeFormat(locale, options);
  // The rule options are plain data. Skip anything that could have
  // custom coercion or lose its value during serialization.
  if (
    Object.values(options).some(
      (value) => !["boolean", "string", "undefined"].includes(typeof value),
    )
  )
    return new Intl.DateTimeFormat(locale, options);
  const key = JSON.stringify([locale, options]);
  const found = writers.get(key);
  if (found) return found;
  const writer = new Intl.DateTimeFormat(locale, options);
  if (writers.size >= 256) writers.clear();
  writers.set(key, writer);
  return writer;
}

type Grid = {
  shown: Date;
  selected?: Date;
  others?: Date[];
  end?: Date;
  today?: Date;
  first?: Date;
  last?: Date;
  weekStart?: number;
  hasRows?: boolean;
  isFilled?: boolean;
};
export const DAY = 86_400_000;

const monthStart = (date: Date) => new Date(Date.UTC(date.getUTCFullYear(), date.getUTCMonth(), 1));
const nextMonth = (date: Date) =>
  new Date(Date.UTC(date.getUTCFullYear(), date.getUTCMonth() + 1, 1));

/** The numbers of the grid of days. A day outside the month on show has none. `hasRows` counts
 * the weeks of the month, and `isFilled` is a month with the days around it. */
function grid(
  action: string,
  { shown, selected, others = [], end, today, first, last, weekStart = 0, hasRows, isFilled }: Grid,
) {
  const start = monthStart(shown);
  return prepare(action, {
    start: instant(start),
    next: instant(nextMonth(shown)),
    weekday: start.getUTCDay(),
    selected: instant(selected),
    others: others.map(instant),
    end: instant(end),
    today: instant(today),
    first: instant(first),
    last: instant(last),
    weekStart,
    hasRows: Boolean(hasRows),
    isFilled: Boolean(isFilled),
  });
}

export const daysOf = (values: Grid) => grid("days", values);

/** The first day of the month after the one on show, and the numbers of its grid: those of the
 * month on show under names of their own. */
export function following({ shown, ...values }: Grid) {
  const next = nextMonth(shown);
  return { shown: next, numbers: grid("following", { ...values, shown: next }) };
}

type Weekdays = { letters?: Record<string, number>; weekday?: string; upper?: boolean };
export function weekdayNames(
  start: number,
  locale: string,
  { letters, weekday, upper }: Weekdays = {},
) {
  const language = new Intl.Locale(locale).language;
  const plan = prepare("weekdays", { start, language, letters, weekday });
  const writer = zonedWriter(locale, { weekday: plan.weekday, timeZone: "UTC" });
  return plan.dates.map((time: number) => {
    const word = writer.format(time).slice(0, plan.count);
    return upper ? word.toLocaleUpperCase(locale) : word;
  });
}

type WeekInfo = { firstDay?: number };
export function weekStartOf(locale: string) {
  const region = new Intl.Locale(locale) as Intl.Locale & {
    getWeekInfo?: () => WeekInfo;
    weekInfo?: WeekInfo;
  };
  const { firstDay } = region.getWeekInfo?.() ?? region.weekInfo ?? {};
  return prepare("weekStart", firstDay);
}

type Week = { weekOfYear: number; yearForWeekOfYear: number };
export function weekOf(
  { weekOfYear, yearForWeekOfYear }: Week,
  locale: string,
  weekStart = weekStartOf(locale),
) {
  const region = new Intl.Locale(locale).maximize().region;
  const newYear = Date.UTC(yearForWeekOfYear, 0, 1);
  const week = prepare("week", {
    newYear,
    weekday: new Date(newYear).getUTCDay(),
    weekStart,
    region,
    weekOfYear,
  });
  return { selected: new Date(week?.selected), end: new Date(week?.end) };
}

/** The days of the month before and of the month after that fill `weeks` rows. With `leads` a
 * month that begins on the first day of a week still comes after a week of the month before. */
export function daysAround(
  shown: Date,
  { days, firstWeekday }: { days: number; firstWeekday: number },
  { weeks, leads }: { weeks: number; leads?: boolean },
) {
  const previous = new Date(monthStart(shown).getTime() - DAY).getUTCDate();
  return prepare("around", { days, firstWeekday, weeks, leads: Boolean(leads), previous });
}

/** The slot of each day of the month on show that the application decorates. */
export function decorationsOf(shown: Date, decorations: { date: Date; decoration: unknown }[]) {
  const positions: Record<string, number> = prepare("decorations", {
    start: instant(monthStart(shown)),
    next: instant(nextMonth(shown)),
    dates: decorations.map(({ date }) => instant(date)),
  });
  return Object.fromEntries(
    Object.entries(positions).map(([slot, at]) => [slot, [decorations[at].decoration]]),
  );
}
