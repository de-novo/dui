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
