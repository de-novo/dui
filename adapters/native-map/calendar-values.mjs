// What a control for a date or a time shows for its value: the texts of its slots and the
// numbers of its days. rules/input/calendar-formats.v1.json has the format of each platform.
// Everything counts in UTC, so a value without a zone reads as it is written.
import { readFileSync } from "node:fs";
import { instant, prepare, yearOf } from "./calendar-rust.mjs";
import {
  daysAround,
  daysOf,
  decorationsOf,
  following,
  weekdayNames,
  weekOf,
  weekStartOf,
} from "./calendar-weeks.mjs";
import { periodSpaces } from "./cldr-facts.mjs";
import { allowedDays, closedDays, dateOf, enteredFacts, enteredTexts, ofFields, secondsOf, yearsOf } from "./calendar-host.mjs";
import { dateWheels, numbersAround, placesOf, wheelsOf, writerFor } from "./wheel-rows.mjs";
import { prepareValue } from "./prepare-value.mjs";

export { dateOf, secondsOf };

const { controls } = JSON.parse(
  readFileSync(new URL("../../rules/input/calendar-formats.v1.json", import.meta.url), "utf8"),
);
const LOCALE = "en-US";
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);

// The caller distinguishes an absent skeleton from a present field with
// no width, for which Intl uses its default.
function skeletonFields(value) {
  if (typeof value !== "string") return;
  const fields = prepare("skeleton", value);
  if (fields) for (const key of Object.keys(fields)) fields[key] ??= undefined;
  return fields;
}

// The two ends of a range, each written by itself.
const ENDS = ["start", "end"];

/** Two dates as a platform joins them: the year stands with each when they have different ones,
 * and with the second unless both are in the year of the date `current` names. */
function joined({ format, dated, join, current, unset }, { selected, end, words, ...values }, locale) {
  if (!selected || !end) return words?.unset?.[unset]?.join(join);
  const [firstShort, lastShort] = prepare("range", {
    selected: yearOf(selected), end: yearOf(end), current: yearOf(own(values, current)),
  });
  const written = (date, short) =>
    new Intl.DateTimeFormat(locale, { ...(short ? format : dated), timeZone: "UTC" }).format(date);
  return [written(selected, firstShort), written(end, lastShort)].join(join);
}

// A clock of 24 hours writes the hour as the short time of the language does.
function withHour(format, locale) {
  if (!format.hour) return format;
  const early = new Intl.DateTimeFormat(locale, {
    timeStyle: "short",
    timeZone: "UTC",
  }).formatToParts(new Date(0));
  const isPadded =
    early.find(({ type }) => type === "hour")?.value.length > 1 &&
    !early.some(({ type }) => type === "dayPeriod");
  return isPadded ? { ...format, hour: "2-digit" } : format;
}

/** The fields of a date alone, with `join` between them. */
const joinedFields = (parts, join) =>
  parts
    .filter(({ type }) => type !== "literal")
    .map(({ value }) => value)
    .join(join);

/** A date as controls of the kind `fields`, one for each part of it and each mark between two, for
 * a platform that gives every part a room of its own. */
function fieldsOf({ of, format, fields }, values, locale) {
  const date = own(values, of);
  if (!date) return;
  const writer = new Intl.DateTimeFormat(locale, { ...withHour(format, locale), timeZone: "UTC" });
  const long = !writer.resolvedOptions().hour12;
  return prepare("fields", { fields, long, parts: periodSpaces(writer.formatToParts(date), locale) });
}

/** The format of a text, which can be another one where the app has the words of a language. */
const usualFormat = (rule, { words }) => (words?.isTranslated && rule.translated) || rule.format;

function textOf(rule, values, locale) {
  if (rule.dated) return joined(rule, values, locale);
  const { of, join, capital } = rule;
  const usual = usualFormat(rule, values);
  const date = own(values, of === "start" ? "selected" : of);
  const format = own(values, `${ENDS.includes(of) ? "selected" : of}Format`) ?? usual;
  if (!date) return;
  const writer = new Intl.DateTimeFormat(locale, { ...withHour(format, locale), timeZone: "UTC" });
  // A range is written once, with what both ends share left out.
  const parts = () =>
    of === "selected" && values.end
      ? writer.formatRangeToParts(date, values.end)
      : writer.formatToParts(date);
  const written = () =>
    periodSpaces(parts(), locale)
      .map(({ value }) => value)
      .join("");
  const text = join === undefined ? written() : joinedFields(writer.formatToParts(date), join);
  const spaced = rule.narrow ? text : text.replaceAll("\u202f", " ");
  return capital ? spaced.charAt(0).toLocaleUpperCase(locale) + spaced.slice(1) : spaced;
}

const clockOf = (rule, { hour, minute, is24Hour }) =>
  prepare("clock", { ...rule, hour, minute, is24Hour });

const timeParts = (seconds) => prepare("parts", seconds);

function timerOf(names, seconds, columns = "hms") {
  return prepareValue("timer", { names, columns, parts: timeParts(seconds) });
}

/** The wheels of a timer, whose columns start at nothing, and the name beside each. */
function timerWheels(
  { timer: usual, wheels },
  { seconds, columns = "hms", ...steps },
  locale,
) {
  const shown = Object.fromEntries(
    Object.entries(wheels).filter(([name]) => columns.includes(name[0])),
  );
  const found = wheelsOf(
    shown,
    { ...steps, selected: new Date(seconds * 1000), is24Hour: true },
    locale,
  );
  const names = steps.words?.timer ?? {
    hour: (count) => (count === 1 ? usual.hour : usual.hours),
    minute: () => usual.minute,
    second: () => usual.second,
    widest: usual,
  };
  const parts = timeParts(seconds);
  const nameOf = (column) => names[column](parts[column]);
  for (const column of Object.keys(shown)) {
    found.slots[`${column}-label`] = [nameOf(column)];
    // The numbers stand where the longest name of the column leaves them.
    found.slots[`${column}-widest`] = [names.widest[`${column}s`] ?? names.widest[column]];
  }
  return found;
}

/** The day a range ends on, from the length of time an application gives it. */
function endOf({ end, choice, selected, interval }) {
  if (end != null) return end;
  const time = prepare("end", { choice, selected: instant(selected), interval });
  return time === undefined ? undefined : new Date(time);
}

/** The weekday the weeks begin on: that of the region the application names for them, or that
 * of the language where the control follows it. */
const weekStartFor = (rule, { weekLocale }, locale) =>
  weekLocale ? weekStartOf(weekLocale) : rule?.localWeeks ? weekStartOf(locale) : undefined;

/** The slots of the numbers that a control writes by itself, for a language whose digits (`zero`
 * is the first one) are not those of the look. */
function ownDigits(rule, { words, is24Hour }, { slots, numbers }) {
  const zero = words?.zero;
  if (!zero) return {};
  return prepareValue("digits", {
    zero, days: rule.grid ? numbers.days : undefined, dial: numbers.hour !== undefined, long: is24Hour,
    hour: rule.clock ? slots.hour : undefined, minute: rule.clock ? slots.minute : undefined,
  });
}

/** The numbers of the days that the app does not allow, in the month on show and, under names of
 * their own, in the one after it. `undefined` when its code was not run for all of them. */
function closedNumbers(values, months) {
  const numbers = months.map(([shown, prefix]) => {
    const closed = closedDays({ ...values, shown });
    return closed && Object.fromEntries(Object.entries(closed).map(([name, day]) => [`${prefix}${name}`, day]));
  });
  return numbers.includes(undefined) ? undefined : Object.assign({}, ...numbers);
}

/** What is left of the entered texts after the check, in the short form that the field writes. */
function checkedEntries(rule, values, locale) {
  const format = rule.texts?.text && usualFormat(rule.texts.text, values);
  return enteredFacts(rule.entered, values, format && new Intl.DateTimeFormat(locale, { ...format, timeZone: "UTC" }));
}

/** The facts of a control with those of its entered texts. A field that stands alone (`fails`)
 * has a state for a text that does not pass. */
const withEntries = (found, { slots, numbers }, { fails }) => ({
  ...found,
  slots: { ...found.slots, ...slots },
  ...(fails ? { states: [fails] } : { numbers: { ...found.numbers, ...numbers } }),
});

function fillGrid(found, rule, values, { shown, variant, locale }) {
  if (rule.grid && shown)
    Object.assign(
      found.numbers,
      daysOf({ ...values, shown, hasRows: rule.rows, isFilled: rule.weeks }),
    );
  const months = [[shown, ""]];
  // A calendar that goes on with the next month under this one.
  if (rule.following?.includes(variant) && shown) {
    const next = following({ ...values, shown });
    months.push([next.shown, "next-"]);
    Object.assign(found.numbers, next.numbers);
    found.slots["next-month"] = [
      textOf(rule.texts.month, { ...values, shown: next.shown }, locale),
    ];
  }
  if (rule.grid && shown && values.allowed) {
    const closed = closedNumbers(values, months);
    if (closed) Object.assign(found.numbers, closed);
    else found.open = ["allowed"];
  }
  const isNamed = values.weekStart !== undefined || (rule.weekdays && locale !== LOCALE);
  if (rule.grid && isNamed)
    found.slots.weekdays = values.words?.weekdays
      ? values.words.weekdays.map((_, at, all) => all[(at + (values.weekStart ?? 0)) % 7])
      : weekdayNames(values.weekStart ?? 0, locale, rule.weekdays);
  if (rule.weeks && shown) Object.assign(found.slots, daysAround(shown, found.numbers, rule));
  // A calendar of whole weeks shows all days of its rows.
  if (rule.wholeWeeks && values.choice === "week" && shown)
    Object.assign(found.slots, daysAround(shown, found.numbers, { weeks: found.numbers.rows }));
  if (rule.grid && values.decorations && shown) {
    found.numbers.decorated = 1;
    Object.assign(found.slots, decorationsOf(shown, values.decorations));
  }
}

/** What `kind` of `look` shows for `values`: the dates `selected`, `end`, `shown`, `today`,
 * `first` and `last`, the time `hour` and `minute`, the timer's `seconds`, the `mode`.
 * A mode can be another kind of control. `open` names the values that do not say enough. `undefined` when the control has no such format or a needed value is missing. */
export function calendarFacts({ platform, look, kind, variant, locale = LOCALE }, given) {
  const usual = own(own(controls, `${platform}/${look}`), kind);
  const rule = prepare("rule", { control: usual, variant, mode: given.mode });
  const values = {
    ...given,
    end: endOf(given),
    weekStart: given.weekStart ?? weekStartFor(rule, given, locale),
  };
  if (given.week)
    Object.assign(values, weekOf(given.week, given.weekLocale ?? locale, values.weekStart));
  if (!rule) return;
  // Texts that a hand entered. Those that pass the check close the dialog, and nothing is left.
  const isChecked = rule.entered && values.entered;
  const entered = isChecked && checkedEntries(rule, values, locale);
  if (isChecked && !entered) return;
  Object.assign(values, entered?.values);
  const selected = values.selected;
  // A calendar without a chosen date opens at today, or at the end of its range nearest to it.
  const shown = own(values, prepare("shown", {
    shown: instant(values.shown), selected: instant(selected), today: instant(values.today),
    first: instant(values.first), last: instant(values.last),
  }));
  const found = { slots: {}, numbers: {}, ...(rule.kind && { kind: rule.kind }) };
  if (rule.variant) found.variant = [variant, rule.variant].filter(Boolean).join("-");
  for (const [slot, text] of Object.entries(rule.texts ?? {})) {
    const written = text.fields
      ? fieldsOf(text, values, locale)
      : textOf(text, { ...values, shown }, locale);
    if (written === undefined) continue;
    found.slots[slot] = [written].flat();
    if (text.unset && !(selected && values.end)) found.numbers[`${slot}-unset`] = 1;
    if (text.isSelected && !entered) Object.assign(found, { selected: { ranges: [[0, written.length]], while: "always" }, numbers: { ...found.numbers, selecting: 1 } });
  }
  fillGrid(found, rule, values, { shown, variant, locale });
  const time =
    values.hour === undefined && selected
      ? { hour: selected.getUTCHours(), minute: selected.getUTCMinutes() }
      : values;
  const parts = [];
  if (rule.years) parts.push(yearsOf(rule.years, values, writerFor({ forms: values.words?.dates }, locale).year) ?? {});
  if (rule.clock && time.hour !== undefined) {
    parts.push(clockOf(rule.clock, { is24Hour: values.is24Hour, minute: 0, ...time }));
    const { separator = ":", isPeriodFirst } = values.words?.clock ?? {};
    if (separator !== ":") found.slots.separator = [separator];
    // A letter needs more room than a mark.
    if (separator === "h") found.numbers["wide-separator"] = 1;
    if (isPeriodFirst) found.numbers["period-first"] = 1;
  }
  // A platform whose wheels have words of their own names them in `columns`.
  if (rule.wheels?.columns) parts.push(dateWheels(rule.wheels, values, locale));
  else if (rule.wheels && !rule.timer) {
    // A control for a time alone may name its hour and minute and no date.
    const { hour, minute } = values;
    const chosen = selected ?? (hour === undefined ? undefined : ofFields({ year: 1970, hour, minute }));
    parts.push(wheelsOf(rule.wheels, { ...values, selected: chosen }, locale));
    if (rule.order && locale !== LOCALE) Object.assign(found.numbers, placesOf(rule.order, locale));
  }
  if (rule.numbers) parts.push(numbersAround(rule.numbers, values));
  if (rule.timer && values.seconds !== undefined)
    parts.push(
      rule.wheels
        ? timerWheels(rule, values, locale)
        : timerOf(rule.timer, values.seconds, values.columns),
    );
  for (const { slots, numbers, variant } of parts) {
    Object.assign(found.slots, slots);
    Object.assign(found.numbers, numbers);
    if (variant) found.variant = variant;
  }
  Object.assign(found.slots, ownDigits(rule, values, found));
  if (rule.entered === "time" && values.isEmpty) for (const name of ["hour", "minute"]) delete found.slots[name];
  return entered ? withEntries(found, entered, rule) : found;
}

const scalar = (kind) => (given) => prepare("scalar", { kind, given });
const lastName = scalar("last");
const whole = scalar("whole");
const wholeOrNone = (value) => (value === null ? null : whole(value));
const step = scalar("step");
const dates = (value, zone) => (value === null ? null : dateOf(value, zone));
const allDates = (values, zone) => {
  const read = values.map((value) => dateOf(value, zone));
  return read.includes(undefined) ? undefined : read;
};
const localeOf = scalar("locale");
const textOrNone = (value) => (value === null || typeof value === "string" ? value : undefined);
/** A week of the year, by its number and the year it counts in. */
function weekFields(value) {
  if (value === null) return null;
  const { weekOfYear, yearForWeekOfYear } = value?.arguments ?? value ?? {};
  return prepare("scalar", { kind: "week", given: { weekOfYear, yearForWeekOfYear } });
}
// How the arguments of a date control read. A value that reads as `undefined` is not known.
const READ = {
  selected: dates,
  others: allDates,
  end: dates,
  shown: dates,
  today: dates,
  first: dates,
  last: dates,
  allowed: allowedDays,
  year: whole,
  month: whole,
  day: whole,
  hour: whole,
  minute: whole,
  firstYear: whole,
  lastYear: wholeOrNone,
  // The numbers of a wheel that has no date.
  count: whole,
  chosen: whole,
  minuteStep: step,
  secondStep: step,
  weekStart: scalar("weekStart"),
  is24Hour: (value) => (typeof value === "boolean" ? value : undefined),
  seconds: secondsOf,
  week: weekFields,
  decorations: (list, zone) => {
    const read = Array.isArray(list)
      ? list.map(({ date, decoration }) => ({ date: dateOf(date, zone), decoration }))
      : [{}];
    return read.every(({ date, decoration }) => date && decoration) ? read : undefined;
  },
  selectedFormat: skeletonFields,
  shownFormat: skeletonFields,
  mode: scalar("mode"),
  choice: lastName,
  interval: secondsOf,
  // What a hand entered in the fields, the application's own messages for it, and whether the
  // fields start empty.
  entered: enteredTexts,
  formatError: textOrNone,
  outsideError: textOrNone,
  orderError: textOrNone,
  timeError: textOrNone,
  isEmpty: (value) => (typeof value === "boolean" ? value : undefined),
  columns: lastName,
  locale: localeOf,
  // What the app's language writes itself: `periods`, `today`, `weekdays`, `wheels`, `timer`, `clock`, `unset`,
  // the forms of its `dates`, its `errors` for entered texts and the first digit of its numbers (`zero`).
  words: (value) => value,
  weekLocale: localeOf,
  zone: (value) => (typeof value === "string" ? value : undefined),
};

/** The parts of an argument that holds several: a range of dates or a time of the day. */
export function calendarParts(name, value) {
  if (name === "range" && value !== null) {
    const [selected, end] = Array.isArray(value)
      ? value
      : [value?.arguments?.start, value?.arguments?.end];
    return { selected, end };
  }
  // Several chosen days, such as the set a calendar with many choices holds.
  if (name === "selected" && Array.isArray(value))
    return { selected: value[0] ?? null, others: value.slice(1) };
  if (name === "limits" && value?.arguments)
    return { first: value.arguments.start, last: value.arguments.end };
  if (name === "limits")
    return Array.isArray(value) ? { first: value[0], last: value[1] } : { first: null };
  if (name === "time")
    return { hour: value?.arguments?.hour, minute: value?.arguments?.minute ?? 0 };
  return { [name]: value };
}

/** Whether a date control can read this value of an argument. */
export const isCalendarValue = (name, value) =>
  Object.entries(calendarParts(name, value)).every(
    ([part, one]) => READ[part]?.(one) !== undefined,
  );

/** What a control shows for the date arguments an application gives it, as `calendarFacts`. */
export function calendarOf(control, given) {
  const values = {};
  for (const [name, value] of Object.entries(given))
    values[name] = READ[name](value, given.zone) ?? undefined;
  // A calendar that counts its months from zero gives the chosen day in three numbers.
  if (values.year !== undefined)
    values.selected = dateOf({
      year: values.year,
      month: (values.month ?? 0) + 1,
      day: values.day || 1,
    });
  return calendarFacts({ ...control, locale: values.locale }, values);
}
