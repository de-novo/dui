// What a control for a date or a time shows for its value. The logic is in
// crates/dui-native-map/examples/bridge/dates.
import { dates } from "./calendar-interop.mts";

type Data = Record<string, any>;

export const calendarFacts = (control: Data, given: Data) => dates("calendarFacts", control, given);
export const calendarOf = (control: Data, given: Data) => dates("calendarOf", control, given);
export const calendarParts = (name: string, value: unknown) => dates("calendarParts", name, value);
export const isCalendarValue = (name: string, value: unknown): boolean =>
  dates("isCalendarValue", name, value);
