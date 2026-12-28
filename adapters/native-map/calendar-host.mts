// Date construction, ICU and application callbacks remain live in Node.
// Rust selects constructor inputs, clock fields, error keys and visible days.
import { instant, prepare, zonedWriter, yearOf } from "./calendar-interop.mts";
import { prepareValue } from "./prepare-value.mjs";
import { returned } from "./callback-results.mjs";

type Fields = {
  year?: unknown;
  month?: unknown;
  day?: unknown;
  hour?: unknown;
  minute?: unknown;
  second?: unknown;
};
type RecordValue = Record<string, any>;
const record = (v: unknown): v is RecordValue =>
  Boolean(v) && typeof v === "object" && !Array.isArray(v);
const own = (object: RecordValue | undefined, key: string) =>
  object && Object.hasOwn(object, key) ? object[key] : undefined;
const utc = ([year, month, day, hour, minute, second]: number[]) =>
  new Date(Date.UTC(year, month, day, hour, minute, second));

export function ofFields(value: Fields & { arguments?: Fields }) {
  const { year, month, day, hour, minute, second } = value.arguments ?? value;
  const plan = prepare("dateInput", { year, month, day, hour, minute, second });
  return plan && utc(plan.utc);
}

export function dateOf(value: unknown, timeZone = "UTC"): Date | undefined {
  if (record(value)) return ofFields(value);
  if (typeof value !== "string" && !Number.isFinite(value)) return;
  const plan = prepare("dateInput", value);
  if (plan.utc) return utc(plan.utc);
  const date = new Date(plan.input);
  if (Number.isNaN(date.getTime())) return;
  if (!plan.instant || timeZone === "UTC") return date;
  const writer = zonedWriter("en-US", {
    timeZone,
    hourCycle: "h23",
    year: "numeric",
    month: "numeric",
    day: "numeric",
    hour: "numeric",
    minute: "numeric",
    second: "numeric",
  });
  return ofFields(
    Object.fromEntries(writer.formatToParts(date).map(({ type, value }) => [type, Number(value)])),
  );
}

export function secondsOf(value: unknown) {
  if (Number.isFinite(value)) return value;
  if (!record(value)) return;
  const { hours = 0, minutes = 0, seconds = 0 } = value.arguments ?? value;
  // JS addition concatenates strings, unlike the preceding multiplications.
  if (typeof seconds === "string" || (typeof seconds === "object" && seconds !== null)) return;
  return prepare("duration", {
    hours: Number(hours),
    minutes: Number(minutes),
    seconds: Number(seconds),
  });
}

type Piece = string | { type: string; options: Intl.DateTimeFormatOptions };
export function formatted(format: string, date: Date, locale = "en-US") {
  const parts: Piece[] | undefined = prepareValue("pattern", {
    format,
    year: date.getUTCFullYear(),
    month: date.getUTCMonth() + 1,
    day: date.getUTCDate(),
    hour: date.getUTCHours(),
    minute: date.getUTCMinutes(),
    second: date.getUTCSeconds(),
  });
  return parts
    ?.map((part) => {
      if (typeof part === "string") return part;
      const writer = zonedWriter(locale, { timeZone: "UTC", ...part.options });
      return writer.formatToParts(date).find(({ type }) => type === part.type)?.value ?? "";
    })
    .join("");
}

export function withClockText(rules: RecordValue, node: RecordValue, locale?: string) {
  const rule = own(rules, node.type?.split(".").at(-1));
  if (!rule) return node;
  const { writes: _writes, ...names } = rule;
  const args = Object.fromEntries(
    Object.values<string>(names).map((key) => [key, own(node.arguments, key)]),
  );
  const request = prepare("clockRequest", {
    rule,
    args,
    numeric: typeof args[names.time] === "number",
  });
  const time = args[names.time];
  const date = request.parse ? dateOf(time, args[names.zone] ?? undefined) : undefined;
  const plan = request.elapsed
    ? prepareValue("elapsed", {
        seconds: secondsOf(args[names.elapsed] ?? 0),
        format: args[names.format],
      })
    : prepareValue("clock", { rule: names, args, instant: request.instant, valid: Boolean(date) });
  const language = locale?.replaceAll("_", "-") ?? "en-US";
  const { format } = plan;
  const pattern = format != null;
  const text =
    date && !plan.reason
      ? pattern
        ? formatted(format, date, language)
        : zonedWriter(language, {
            timeZone: "UTC",
            hour: "numeric",
            minute: "2-digit",
            hourCycle: plan.long ? "h23" : "h12",
          }).format(date)
      : plan.text;
  const reply = prepare("clockText", {
    name: node.type,
    text,
    reason: plan.reason,
    pattern,
    plain: !request.elapsed && !pattern,
  });
  const rest = Object.fromEntries(
    Object.entries(node.arguments ?? {}).filter(([name]) => !request.remove.includes(name)),
  );
  if (reply.unknown) return { ...node, arguments: rest, unknown: reply.unknown };
  return { ...node, arguments: { ...rest, text: reply.text } };
}

export function allowedDays(value: any) {
  const { isSelectableDate: days, isSelectableYear: years } = value?.arguments ?? {};
  const answers = { days: returned(days), years: returned(years) };
  const plan = prepareValue("allowed", {
    all: value === null,
    name: typeof value === "string" ? value : undefined,
    days: days !== undefined,
    years: years !== undefined,
    answers,
  });
  if (!plan) return;
  return Object.keys(plan).length ? answers : {};
}
const DAY = 86_400_000;
export function closedDays({
  allowed: { days, years } = {},
  shown,
}: {
  allowed?: { days?: object; years?: object };
  shown: Date;
}) {
  const [year, month] = [shown.getUTCFullYear(), shown.getUTCMonth()];
  const [start, next] = [Date.UTC(year, month, 1), Date.UTC(year, month + 1, 1)];
  const keys = Array.from({ length: (next - start) / DAY }, (_, at) =>
    new Date(start + at * DAY).toISOString().slice(0, 10),
  );
  return prepare("closed", { year: String(year), keys, days, years });
}
export function yearsOf(
  { columns, least, above }: RecordValue,
  { first, last, selected, today }: RecordValue,
  written: (value: number) => string = String,
) {
  const window = prepare("years", {
    columns,
    least,
    above,
    first: instant(first),
    last: instant(last),
    from: yearOf(first),
    to: yearOf(last),
    selected: yearOf(selected),
    today: yearOf(today),
  });
  if (!window) return;
  const { start, length, numbers } = window;
  return { slots: { years: Array.from({ length }, (_, at) => written(start + at)) }, numbers };
}
export function dateIn(text: string, writer: Intl.DateTimeFormat) {
  const fields = prepare("enteredDate", { text, parts: writer.formatToParts(new Date(0)) });
  if (!fields) return;
  const date = new Date(0);
  date.setUTCFullYear(fields.year, fields.month - 1, fields.day);
  return date;
}

// Each error word can be an application callback. Ask for it only if
// selected and preserve the original dates for the dialog's headline.
export function enteredFacts(sort: string, values: RecordValue, writer: Intl.DateTimeFormat) {
  const { entered, first, last, is24Hour, words } = values;
  const request = prepare("entryRequest", { sort, length: entered.length, entered, is24Hour });
  if (!request) return;
  const say = (name: string) => values[`${name}Error`] ?? words?.errors?.[name]?.();
  if (request.time) {
    const time = request.time;
    return {
      ...prepareValue("messages", { time, entered, messages: { time: say("time") } }),
      values: {},
    };
  }
  const read = entered.map((text: string) => dateIn(text, writer));
  const dates = read.map(instant);
  const { messages: keys, reversed } = prepare("entry", {
    dates,
    first: instant(first),
    last: instant(last),
  });
  const messages = Object.fromEntries(
    keys.map((key: string, i: number) => [i, key ? say(key) : undefined]),
  );
  const order = reversed && Object.values(messages).every((message) => message === undefined);
  if (order) messages[0] = say("order");
  const writes = prepareValue("messages", { dates, entered, messages, order });
  if (writes)
    return { ...writes, values: read.length > 1 ? { selected: read[0], end: read[1] } : {} };
}
export const enteredTexts = (value: unknown) => prepare("enteredTexts", value);
