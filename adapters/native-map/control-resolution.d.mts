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
