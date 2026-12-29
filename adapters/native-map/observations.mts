// Synchronous adapter for live SDK values. Rust sees only observations, never
// the caller's callbacks, circular references or mutable source objects.
import { call, exceptionalDimension, expandGroups } from "./rust.mts";
import { Missing } from "./missing-fact.mts";
type Fields = Record<string, any>;
type Like = (path: string, value: unknown, extra?: Fields) => unknown;
type Context = {
  rule: Fields;
  read: { path: string; value: any }[];
  near: (key: string) => unknown;
  like: Like;
};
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
export function place(
  placement: unknown,
  value: unknown,
  decode?: (key: string, value: any) => unknown,
) {
  const result = call({ placement, value }, undefined, decode);
  if (result?.error) throw new Missing(result.error);
  return result;
}
export function measurement(value: any) {
  const x = +value;
  return exceptionalDimension(x) ? (Object.is(x, -0) ? "-0" : String(x)) : x;
}
const restore = (_: string, value: any) =>
  typeof value?.$dimension === "string" ? Number(value.$dimension) : value;
export function display(operation: string, value: unknown) {
  return place({ display: operation }, value, restore);
}
export function placed(rows: Fields[] | null, like: Like, original: unknown) {
  if (rows === null) return {};
  return {
    gives: rows.map(({ path, value, original: retain, ...more }) =>
      like(path, retain ? original : value, more),
    ),
  };
}
// Only an observed result unwraps. A string describes unexecuted source.
export function returned<T>(
  value: T,
): T extends { result: infer R } ? R : T extends string ? undefined : T;

export function returned(value: any) {
  const what = observe({
    op: "returned",
    own: value !== null && typeof value === "object" && Object.hasOwn(value, "result"),
    source: typeof value === "string",
  });
  return what === "result" ? value.result : what === "absent" ? undefined : value;
}
export const callbackRules = {
  callback({ rule, read, near, like }: Context) {
    const { value, path } = read.at(-1)!;
    if (value === null) return {};
    const present = typeof value === "object" && "result" in value;
    const result = present ? value.result : undefined;
    const plan = observe({
      op: "callback",
      present,
      each: !!rule.each,
      array: Array.isArray(result),
      wrap: !!rule.as && result !== null,
    });
    if (plan.error) throw new Missing(path + plan.error);
    if (!plan.near)
      return { gives: [like(rule.gives, plan.wrap ? { [rule.as]: result } : result)] };
    const axis = near(plan.near) ?? rule.axis;
    if (!axis) throw new Missing(plan.missing);
    return {
      gives: result.map((item: unknown, index: number) =>
        like(rule.gives[axis], item, observe({ op: "item", name: String(rule.each), index })),
      ),
    };
  },
  callbackPlace({ rule, read, like }: Context) {
    const { value, path } = read.at(-1)!;
    if (value === null) return {};
    const { dx, dy } = value?.result ?? {};
    const point = { dx, dy };
    const plan = observe({
      op: "point",
      path: String(rule.gives),
      valid: Number.isFinite(dx) && Number.isFinite(dy),
    });
    if (plan.error) throw new Missing(path + plan.error);
    return {
      gives: plan.map((row: { path: string; field: keyof typeof point; unit: string }) =>
        like(row.path, point[row.field], { unit: row.unit }),
      ),
    };
  },
};
// Content rules and constructor arguments arrive as untyped records. Entries
// that cannot be expanded are retained verbatim for the caller to diagnose.
export type Groups = Record<string, string | string[]>;
export function ungrouped(entries: unknown, groups?: Groups): unknown[];

export function ungrouped(entries: unknown, groups: Groups = {}): unknown[] {
  return expandGroups(entries, groups);
}
export const pathOf = (path: unknown): string | undefined =>
  typeof path === "string" ? observe({ op: "keyPath", path }) : undefined;
export const valueAt = (entry: any, path?: string) =>
  path
    ?.split(".")
    .reduce((inner, key) => (inner && Object.hasOwn(inner, key) ? inner[key] : undefined), entry);
