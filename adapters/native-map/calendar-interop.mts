// Rust reads and builds live dates through these host services only. It cannot
// hold a Date or an ICU formatter itself, nor raise a JS exception.
import { checkedProject } from "./rust.mts";

export const host = {
  Date,
  Intl,
  Number,
  RegExp,
  Error,
  RangeError,
  TypeError,
  parse: JSON.parse,
  stringify: JSON.stringify,
  construct: Reflect.construct,
  method: (target: any, name: string, args: unknown[]) => target[name](...args),
  // Formatters that later calls reuse. Rust chooses the keys and the limit.
  caches: { writers: {} },
};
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
type Weekdays = { letters?: Record<string, number>; weekday?: string; upper?: boolean };
type Week = { weekOfYear: number; yearForWeekOfYear: number };
type Month = { days: number; firstWeekday: number };
type Rows = { weeks: number; leads?: boolean };

export const dates = (operation: string, ...args: unknown[]) =>
  checkedProject("live_dates", operation, args, undefined, undefined, host);
export const daysOf = (values: Grid) => dates("daysOf", values);
export const following = (values: Grid) => dates("following", values);
export const weekdayNames = (start: number, locale: string, style?: Weekdays) =>
  dates("weekdayNames", start, locale, style);
export const weekStartOf = (locale: string) => dates("weekStartOf", locale);
export const weekOf = (week: Week, locale: string, weekStart?: number) =>
  dates("weekOf", week, locale, weekStart);
export const daysAround = (shown: Date, month: Month, rows: Rows) =>
  dates("daysAround", shown, month, rows);
export const decorationsOf = (shown: Date, decorations: { date: Date; decoration: unknown }[]) =>
  dates("decorationsOf", shown, decorations);
