import { dates } from "./calendar-interop.mts";

type Data = Record<string, any>;
type Allowed = { days?: object; years?: object };

export const dateOf = (value: unknown, timeZone?: string): Date | undefined =>
  dates("dateOf", value, timeZone);
export const secondsOf = (value: unknown) => dates("secondsOf", value);
export const formatted = (format: string, date: Date, locale?: string): string | undefined =>
  dates("formatted", format, date, locale);
export const withClockText = (rules: Data, node: Data, locale?: string) =>
  dates("withClockText", rules, node, locale);
export const closedDays = (month: { allowed?: Allowed; shown: Date }) => dates("closedDays", month);
export const yearsOf = (rule: Data, values: Data, written?: (value: number) => string) =>
  dates("yearsOf", rule, values, written);
export const dateIn = (text: string, writer: Intl.DateTimeFormat): Date | undefined =>
  dates("dateIn", text, writer);
