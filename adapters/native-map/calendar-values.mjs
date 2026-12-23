// What a control for a date or a time shows for its value: the texts of its slots and the
// numbers of its days. rules/input/calendar-formats.v1.json has the format of each platform.
// Everything counts in UTC, so a value without a zone reads as it is written.
import { readFileSync } from "node:fs";
import { daysAround, daysOf, weekdayNames, weekStartOf } from "./calendar-weeks.mjs";

const { controls } = JSON.parse(
  readFileSync(new URL("../../rules/input/calendar-formats.v1.json", import.meta.url), "utf8"),
);
const LOCALE = "en-US";
const isRecord = (value) => !!value && typeof value === "object" && !Array.isArray(value);
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const pad = (number, digits) => String(number).padStart(digits, "0");

/** The fields of a date an application writes: `{year, month, day, hour, minute, second}`,
 * also as the arguments of an object such as `DateTime`. */
function ofFields(value) {
  const { year, month = 1, day = 1, hour = 0, minute = 0, second = 0 } = value.arguments ?? value;
  const fields = [year, month, day, hour, minute, second];
  return fields.every(Number.isInteger) ? new Date(Date.UTC(year, month - 1, day, hour, minute, second)) : undefined;
}

// The time an instant has in a zone, as if it were written there.
function inZone(date, timeZone) {
  const format = new Intl.DateTimeFormat("en-US", {
    timeZone, hourCycle: "h23", year: "numeric", month: "numeric", day: "numeric", hour: "numeric", minute: "numeric", second: "numeric",
  });
  return ofFields(Object.fromEntries(format.formatToParts(date).map(({ type, value }) => [type, Number(value)])));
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
  const all = hours * 3600 + minutes * 60 + seconds;
  return Number.isFinite(all) ? all : undefined;
}

// The fields of a Unicode date skeleton such as `yMMMd`, with which an application asks for
// another format.
const FIELDS = {
  y: () => ({ year: "numeric" }),
  M: (length) => ({ month: ["numeric", "2-digit", "short", "long", "narrow"][length - 1] }),
  d: (length) => ({ day: ["numeric", "2-digit"][length - 1] }),
  E: (length) => ({ weekday: ["short", "short", "short", "long", "narrow"][length - 1] }),
};
function skeletonFields(skeleton) {
  if (typeof skeleton !== "string") return;
  const runs = skeleton.match(/(.)\1*/g) ?? [];
  if (!runs.length || !runs.every(([letter]) => own(FIELDS, letter))) return;
  return Object.assign({}, ...runs.map((run) => FIELDS[run[0]](run.length)));
}

// A clock of 24 hours writes the hour as the short time of the language does.
function withHour(format, locale) {
  if (!format.hour) return format;
  const early = new Intl.DateTimeFormat(locale, { timeStyle: "short", timeZone: "UTC" }).formatToParts(new Date(0));
  return { ...format, hour: early.find(({ type }) => type === "hour")?.value.length > 1 && !early.some(({ type }) => type === "dayPeriod") ? "2-digit" : format.hour };
}

const PADDED = ["month", "day", "hour"];

function textOf({ of, format: usual, join, pad: space }, values, locale) {
  const date = own(values, of);
  const format = own(values, `${of}Format`) ?? usual;
  if (!date) return;
  const writer = new Intl.DateTimeFormat(locale, { ...withHour(format, locale), timeZone: "UTC" });
  // A platform that writes the fields one after another, without what a sentence has.
  if (join !== undefined) return writer.formatToParts(date).filter(({ type }) => type !== "literal").map(({ value }) => value).join(join);
  // Each number stands in the room of two digits.
  if (space !== undefined) return writer.formatToParts(date).map(({ type, value }) => (PADDED.includes(type) && /^\d$/.test(value) ? space + value : value)).join("").replaceAll("\u202f", " ");
  // A range is written once, with what both ends share left out.
  const text = of === "selected" && values.end ? writer.formatRange(date, values.end) : writer.format(date);
  return text.replaceAll("\u202f", " ");
}

function clockOf({ digits, period }, { hour, minute, is24Hour }) {
  const shown = is24Hour ? hour : hour % 12 || 12;
  const slots = { hour: [pad(shown, is24Hour ? 2 : digits)], minute: [pad(minute, 2)] };
  const half = hour < 12 ? "AM" : "PM";
  if (!is24Hour && period === "slot") slots.period = [half];
  const variant = is24Hour ? "twenty-four" : hour >= 12 ? "pm" : undefined;
  return { slots, numbers: { hour: shown }, ...(period === "variant" && variant ? { variant } : {}) };
}

function timerOf(names, seconds, columns = "hms") {
  const [hour, minute, second] = [Math.floor(seconds / 3600), Math.floor(seconds / 60) % 60, seconds % 60];
  const slots = {};
  if (columns.includes("h")) slots.hour = [`${hour} ${hour === 1 ? names.hour : names.hours}`];
  if (columns.includes("m")) slots.minute = [`${minute} ${names.minute}`];
  if (columns.includes("s")) slots.second = [`${second} ${names.second}`];
  return { slots, numbers: {} };
}

/** The rule of a control in its mode. A control that shows several parts at once has a list of
 * modes, whose formats join in one text. */
function ruleOf(control, mode) {
  if (!control?.modes) return control;
  const rules = [mode ?? control.mode].flat().map((name) => own(control.modes, name));
  if (rules.length < 2 || rules.includes(undefined)) return rules[0] && !rules.includes(undefined) ? { ...control, ...rules[0] } : undefined;
  const texts = {};
  for (const [slot, text] of rules.flatMap((rule) => Object.entries(rule.texts ?? {}))) {
    texts[slot] = { ...texts[slot], ...text, format: { ...texts[slot]?.format, ...text.format } };
  }
  return Object.assign({}, control, ...rules, { texts });
}

/** The day a range ends on, from the length of time an application gives it. */
const endOf = ({ end, choice, selected, interval }) =>
  end ?? (choice === "range" && selected && interval !== undefined ? new Date(selected.getTime() + interval * 1000) : undefined);

/** What `kind` of `look` shows for `values`: the dates `selected`, `end`, `shown`, `today`,
 * `first` and `last`, the time `hour` and `minute`, the timer's `seconds`, the `mode`.
 * `undefined` when the control has no such format or a needed value is missing. */
export function calendarFacts({ platform, look, kind, locale = LOCALE }, values) {
  const control = own(own(controls, `${platform}/${look}`), kind);
  const rule = ruleOf(control, values.mode);
  if (!rule) return;
  const selected = values.selected;
  const shown = values.shown ?? selected ?? values.today ?? values.first;
  const found = { slots: {}, numbers: {} };
  for (const [slot, text] of Object.entries(rule.texts ?? {})) {
    const written = textOf(text, { ...values, shown }, locale);
    if (written !== undefined) found.slots[slot] = [written];
  }
  const weekStart = values.weekStart ?? (rule.localWeeks ? weekStartOf(locale) : undefined);
  if (rule.grid && shown) Object.assign(found.numbers, daysOf({ ...values, end: endOf(values), shown, weekStart, isFilled: rule.weeks }));
  if (rule.grid && weekStart !== undefined) found.slots.weekdays = weekdayNames(weekStart, locale, rule.weekdays);
  if (rule.weeks && shown) Object.assign(found.slots, daysAround(shown, found.numbers, rule.weeks));
  if (rule.variant) found.variant = rule.variant;
  const time = values.hour === undefined && selected ? { hour: selected.getUTCHours(), minute: selected.getUTCMinutes() } : values;
  const parts = [];
  if (rule.clock && time.hour !== undefined) parts.push(clockOf(rule.clock, { is24Hour: values.is24Hour, minute: 0, ...time }));
  if (rule.timer && values.seconds !== undefined) parts.push(timerOf(rule.timer, values.seconds, values.columns));
  for (const { slots, numbers, variant } of parts) {
    Object.assign(found.slots, slots);
    Object.assign(found.numbers, numbers);
    if (variant) found.variant = variant;
  }
  return found;
}

const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : undefined);
const whole = (value) => (Number.isInteger(value) ? value : undefined);
const dates = (value, zone) => (value === null ? null : dateOf(value, zone));
// How the arguments of a date control read. A value that reads as `undefined` is not known.
const READ = {
  selected: dates, end: dates, shown: dates, today: dates, first: dates, last: dates,
  year: whole, month: whole, day: whole, hour: whole, minute: whole,
  // 1 is Sunday, as the calendars of Java and Foundation count.
  weekStart: (value) => (Number.isInteger(value) && value >= 1 && value <= 7 ? value - 1 : undefined),
  is24Hour: (value) => (typeof value === "boolean" ? value : undefined),
  seconds: secondsOf,
  selectedFormat: skeletonFields,
  shownFormat: skeletonFields,
  mode: (value) => (Array.isArray(value) ? (value.length && value.every(lastName) ? value.map(lastName) : undefined) : lastName(value)),
  choice: lastName,
  interval: secondsOf,
  columns: (value) => lastName(value),
  locale: (value) => (typeof value === "string" ? value.replaceAll("_", "-") : undefined),
  zone: (value) => (typeof value === "string" ? value : undefined),
};

/** The parts of an argument that holds several: a range of dates or a time of the day. */
export function calendarParts(name, value) {
  if (name === "range" && value !== null) {
    const [selected, end] = Array.isArray(value) ? value : [value?.arguments?.start, value?.arguments?.end];
    return { selected, end };
  }
  if (name === "limits") return Array.isArray(value) ? { first: value[0], last: value[1] } : { first: null };
  if (name === "time") return { hour: value?.arguments?.hour, minute: value?.arguments?.minute ?? 0 };
  return { [name]: value };
}

/** Whether a date control can read this value of an argument. */
export const isCalendarValue = (name, value) =>
  Object.entries(calendarParts(name, value)).every(([part, one]) => READ[part]?.(one) !== undefined);

/** What a control shows for the date arguments an application gives it, as `calendarFacts`. */
export function calendarOf(control, given) {
  const values = {};
  for (const [name, value] of Object.entries(given)) values[name] = READ[name](value, given.zone) ?? undefined;
  // A calendar that counts its months from zero gives the chosen day in three numbers.
  if (values.year !== undefined) values.selected = dateOf({ year: values.year, month: (values.month ?? 0) + 1, day: values.day || 1 });
  return calendarFacts({ ...control, locale: values.locale }, values);
}
