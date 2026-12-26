// Date construction, time zones and localized strings stay on the host.
// The converter selects the clock format and the fields to request.
import { instant, prepare, yearOf } from "./calendar-rust.mjs";
import { prepareValue } from "./prepare-value.mjs";
import { returned } from "./callback-results.mjs";

const LOCALE = "en-US";
const isRecord = (value) => !!value && typeof value === "object" && !Array.isArray(value);
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
/** The fields of a date an application writes: `{year, month, day, hour, minute, second}`,
 * also as the arguments of an object such as `DateTime`. */
export function ofFields(value) {
  const { year, month = 1, day = 1, hour = 0, minute = 0, second = 0 } = value.arguments ?? value;
  const fields = [year, month, day, hour, minute, second];
  return fields.every(Number.isInteger)
    ? new Date(Date.UTC(year, month - 1, day, hour, minute, second))
    : undefined;
}

// The time an instant has in a zone, as if it were written there.
function inZone(date, timeZone) {
  const format = new Intl.DateTimeFormat("en-US", {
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
    Object.fromEntries(format.formatToParts(date).map(({ type, value }) => [type, Number(value)])),
  );
}

/** A date as UTC fields: from its fields, an ISO text, the `mm/dd/yyyy` of an Android layout
 * or milliseconds since 1970. An instant,
 * which a number and a text with a zone are, takes the zone of the control. */
export function dateOf(value, timeZone = "UTC") {
  if (isRecord(value)) return ofFields(value);
  const american = typeof value === "string" && value.match(/^(\d\d?)\/(\d\d?)\/(\d{4})$/);
  if (american) return ofFields({ month: +american[1], day: +american[2], year: +american[3] });
  const text = typeof value === "string";
  if (!text && !Number.isFinite(value)) return;
  const instant = !text || /(Z|[+-]\d\d:?\d\d)$/.test(value);
  const date = new Date(text && !instant && value.includes("T") ? value + "Z" : value);
  if (Number.isNaN(date.getTime())) return;
  return instant && timeZone !== "UTC" ? inZone(date, timeZone) : date;
}

/** A length of time in seconds: a number of them, or an object such as `Duration`. */
export function secondsOf(value) {
  if (Number.isFinite(value)) return value;
  if (!isRecord(value)) return;
  const { hours = 0, minutes = 0, seconds = 0 } = value.arguments ?? value;
  // Preserve numeric coercion of multiplied fields. An added string or
  // object would concatenate, so it cannot yield a finite duration.
  if (typeof seconds === "string" || (typeof seconds === "object" && seconds !== null)) return;
  return prepare("duration", { hours: Number(hours), minutes: Number(minutes), seconds: Number(seconds) });
}

export function formatted(format, date, locale = LOCALE) {
  const parts = prepareValue("pattern", {
    format, year: yearOf(date), month: date.getUTCMonth() + 1, day: date.getUTCDate(),
    hour: date.getUTCHours(), minute: date.getUTCMinutes(), second: date.getUTCSeconds(),
  });
  return parts?.map((part) => {
    if (typeof part === "string") return part;
    const writer = new Intl.DateTimeFormat(locale, { timeZone: "UTC", ...part.options });
    return writer.formatToParts(date).find(({ type }) => type === part.type)?.value ?? "";
  }).join("");
}

function timeOfDay(rule, args, locale) {
  const time = own(args, rule.time);
  const zone = own(args, rule.zone);
  const isInstant = typeof time === "number" || /(Z|[+-]\d\d:?\d\d)$/.test(time);
  const date = zone == null || isInstant ? dateOf(time, zone ?? undefined) : undefined;
  const observed = Object.fromEntries(Object.values(rule).map((key) => [key, own(args, key)]));
  const plan = prepareValue("clock", { rule, args: observed, instant: isInstant, valid: Boolean(date) });
  if (plan.reason) return plan;
  if (plan.format != null) {
    const text = formatted(plan.format, date, locale);
    return text === undefined ? { reason: "the name of the time zone" } : { text };
  }
  const writer = new Intl.DateTimeFormat(locale ?? LOCALE, {
    timeZone: "UTC", hour: "numeric", minute: "2-digit", hourCycle: plan.long ? "h23" : "h12",
  });
  return { text: writer.format(date).replaceAll("\u202f", " ") };
}

export function withClockText(rules, node, locale) {
  const rule = own(rules, node.type?.split(".").at(-1));
  if (!rule) return node;
  const { writes, ...names } = rule;
  const { text, reason } = writes === "elapsed"
    ? prepareValue("elapsed", { seconds: secondsOf(own(node.arguments, names.elapsed) ?? 0), format: own(node.arguments, names.format) })
    : timeOfDay(names, node.arguments, locale?.replaceAll("_", "-"));
  const read = Object.values(names);
  const rest = Object.fromEntries(Object.entries(node.arguments ?? {}).filter(([name]) => !read.includes(name)));
  if (reason) return { ...node, arguments: rest, unknown: `The text of ${node.type} depends on ${reason}` };
  return { ...node, arguments: { ...rest, text } };
}

export function allowedDays(value) {
  const { isSelectableDate: days, isSelectableYear: years } = value?.arguments ?? {};
  const answers = { days: returned(days), years: returned(years) };
  const plan = prepareValue("allowed", {
    all: value === null, name: typeof value === "string" ? value : undefined,
    days: days !== undefined, years: years !== undefined, answers,
  });
  if (!plan) return;
  return Object.keys(plan).length ? answers : {};
}
const DAY = 86_400_000;
export function closedDays({ allowed: { days, years } = {}, shown }) {
  const [year, month] = [shown.getUTCFullYear(), shown.getUTCMonth()];
  const [start, next] = [Date.UTC(year, month, 1), Date.UTC(year, month + 1, 1)];
  const keys = Array.from({ length: (next - start) / DAY }, (_, at) =>
    new Date(start + at * DAY).toISOString().slice(0, 10),
  );
  return prepare("closed", { year: String(year), keys, days, years });
}
export function yearsOf({ columns, least, above }, { first, last, selected, today }, written = String) {
  const window = prepare("years", {
    columns, least, above, first: instant(first), last: instant(last),
    from: yearOf(first), to: yearOf(last), selected: yearOf(selected), today: yearOf(today),
  });
  if (!window) return;
  const { start, length, numbers } = window;
  return { slots: { years: Array.from({ length }, (_, at) => written(start + at)) }, numbers };
}
const isText = (value) => typeof value === "string";
const escaped = (text) => text.replaceAll(/[.*+?^${}()|[\]\\]/g, "\\$&");

/** The date a text names in the short numeric form of `writer`: its fields in their order, with
 * the same marks between them, and a day that is there. */
export function dateIn(text, writer) {
  const parts = writer.formatToParts(new Date(0));
  const pattern = parts.map(({ type, value }) => (type === "literal" ? escaped(value) : "(\\d+)")).join("");
  const found = new RegExp(`^${pattern}$`).exec(text.trim());
  if (!found) return;
  const fields = parts.filter(({ type }) => type !== "literal").map(({ type }, at) => [type, Number(found[at + 1])]);
  const { year, month, day } = Object.fromEntries(fields);
  const date = new Date(0);
  date.setUTCFullYear(year, month - 1, day);
  return year > 0 && date.getUTCMonth() === month - 1 && date.getUTCDate() === day ? date : undefined;
}

// Each error word can be an application callback. Ask for it only if
// selected and preserve the original dates for the dialog's headline.
export function enteredFacts(sort, values, writer) {
  const { entered, first, last, is24Hour, words } = values;
  if (entered.length !== (sort === "date" ? 1 : 2)) return;
  const say = (name) => values[`${name}Error`] ?? words?.errors?.[name]?.();
  if (sort === "time") {
    const time = prepare("entry", { time: entered, is24Hour });
    if (time.every(Boolean)) return;
    return { ...prepareValue("messages", { time, entered, messages: { time: say("time") } }), values: {} };
  }
  const read = entered.map((text) => dateIn(text, writer));
  const dates = read.map(instant);
  const { messages: keys, reversed } = prepare("entry", { dates, first: instant(first), last: instant(last) });
  const messages = Object.fromEntries(keys.map((key, i) => [i, key ? say(key) : undefined]));
  const order = reversed && Object.values(messages).every((message) => message === undefined);
  if (order) messages[0] = say("order");
  const writes = prepareValue("messages", { dates, entered, messages, order });
  if (writes) return { ...writes, values: read.length > 1 ? { selected: read[0], end: read[1] } : {} };
}
export function enteredTexts(value) {
  const texts = [value].flat();
  return texts.length && texts.every(isText) ? texts : undefined;
}
