// Bindings for live SDK values. Rust receives the original objects and
// callbacks and returns the same references, never copies of them.
import { call, expandGroups } from "./rust.mts";
import { readers } from "./inputs.mts";
type Fields = Record<string, any>;
type Like = (path: string, value: unknown, extra?: Fields) => unknown;
export const observe = (observation: object) => call({ observation });
// The calendar host sends one of these requests to Rust preparation.
type ClockPlan = { reason?: string; format?: string | null; long?: boolean; text?: string };
type PatternPart = string | { type: string; options: Intl.DateTimeFormatOptions };
type Slots = Record<string, string[]>;
type Writes = { slots: Slots; numbers: Record<string, number> };
type Messages = { entered: string[]; messages: Record<string, string | undefined> };
type CalendarRequests = {
  pattern: {
    format: string;
    year: number;
    month: number;
    day: number;
    hour: number;
    minute: number;
    second: number;
  };
  elapsed: { seconds: number | undefined; format?: string };
  clock: {
    rule: Record<string, string>;
    args: Record<string, unknown>;
    instant: boolean;
    valid: boolean;
  };
  allowed: {
    all: boolean;
    name?: string;
    days: boolean;
    years: boolean;
    answers: { days: unknown; years: unknown };
  };
  messages: Messages & ({ time: boolean[] } | { dates: (number | undefined)[]; order: boolean });
  timer: {
    names: Record<string, string>;
    columns: string;
    parts: { hour: number; minute: number; second: number };
  };
  digits: {
    zero: string;
    days?: number;
    dial: boolean;
    long?: boolean;
    hour?: string[];
    minute?: string[];
  };
};
type CalendarReplies = {
  pattern: PatternPart[] | undefined;
  elapsed: ClockPlan;
  clock: ClockPlan;
  allowed: Partial<Record<"days" | "years", Record<string, boolean>>> | undefined;
  messages: Writes | undefined;
  timer: Writes | undefined;
  digits: Slots | undefined;
};

export function prepareValue<K extends keyof CalendarRequests>(
  preparation: K,
  value: CalendarRequests[K],
): CalendarReplies[K];

export function prepareValue(preparation: string, value: unknown) {
  return call({ preparation, value }) ?? undefined;
}
export const resolve = (
  resolution: object | "palette" | "pair" | "seed" | "beside" | "inside" | "outside" | "used",
  value: unknown,
) => call({ resolution, value }) ?? undefined;
type CalendarPart =
  | "self"
  | "head"
  | "tail"
  | "0"
  | "1"
  | "start"
  | "end"
  | "hour"
  | "minute"
  | null;

export function plan(
  control: "calendarParts",
  value: { name: string; array: boolean; null: boolean; args: boolean },
): Record<string, CalendarPart>;
export function plan(
  control: "calendarDate",
  value: { year: number; month?: number; day?: number },
): { year: number; month: number; day: number };

export function plan(control: string, value: unknown) {
  return resolve({ control }, value);
}
export const place = (placement: unknown, value: unknown) => readers("place", placement, value);
export const measurement = (value: any): number | string => readers("measurement", value);
export const display = (operation: string, value: unknown) => readers("display", operation, value);
export const placed = (rows: Fields[] | null, like: Like, original: unknown) =>
  readers("placed", rows, like, original);
export const returned = <T,>(
  value: T,
): T extends { result: infer R } ? R : T extends string ? undefined : T =>
  readers("returned", value);
export const callbackRules = {
  callback: (context: object) => readers("callback", context),
  callbackPlace: (context: object) => readers("callbackPlace", context),
};
// Entries that cannot be expanded are retained verbatim for the caller to diagnose.
export type Groups = Record<string, string | string[]>;
export const ungrouped = (entries: unknown, groups?: Groups) => expandGroups(entries, groups!);
