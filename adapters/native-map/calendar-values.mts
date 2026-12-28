// What a control for a date or a time shows for its value: the texts of its slots and the
// numbers of its days. rules/input/calendar-formats.v1.json has the format of each platform.
// Everything counts in UTC, so a value without a zone reads as it is written.
import { plan } from "./control-resolution.mjs";
import {
  instant,
  prepare,
  zonedWriter,
  yearOf,
  daysAround,
  daysOf,
  decorationsOf,
  following,
  weekdayNames,
  weekOf,
  weekStartOf,
} from "./calendar-interop.mts";
import {
  allowedDays,
  closedDays,
  dateOf,
  enteredFacts,
  enteredTexts,
  ofFields,
  secondsOf,
  yearsOf,
} from "./calendar-host.mts";
import { dateWheels, numbersAround, placesOf, wheelsOf, yearWriter } from "./wheel-rows.mts";
import { prepareValue } from "./prepare-value.mjs";

export { dateOf, secondsOf };

type Data = Record<string, any>;
const LOCALE = "en-US";
const own = (object: Data, key: string) =>
  object && Object.hasOwn(object, key) ? object[key] : undefined;

// The caller distinguishes an absent skeleton from a present field with
// no width, for which Intl uses its default.
function skeletonFields(value: unknown) {
  if (typeof value !== "string") return;
  const fields = prepare("skeleton", value);
  if (fields) for (const key of Object.keys(fields)) fields[key] ??= undefined;
  return fields;
}

/** Two dates as a platform joins them: the year stands with each when they have different ones,
 * and with the second unless both are in the year of the date `current` names. */
function joined(
  { format, dated, join, current, unset }: Data,
  { selected, end, words, ...values }: Data,
  locale: string,
) {
  if (!selected || !end) return words?.unset?.[unset]?.join(join);
  const [firstShort, lastShort] = prepare("range", {
    selected: yearOf(selected),
    end: yearOf(end),
    current: yearOf(own(values, current)),
  });
  const written = (date: Date, short: boolean) =>
    zonedWriter(locale, { ...(short ? format : dated), timeZone: "UTC" }).format(date);
  return [written(selected, firstShort), written(end, lastShort)].join(join);
}

// Cache only stable ICU queries. Leave locale objects and lists to Intl.
const languages = new Map<string, string>();
function languageOf(locale: string) {
  if (typeof locale !== "string") return new Intl.Locale(locale).language;
  const known = languages.get(locale);
  if (known !== undefined) return known;
  const language = new Intl.Locale(locale).language;
  if (languages.size >= 256) languages.clear();
  languages.set(locale, language);
  return language;
}

const midnight = new WeakMap<Intl.DateTimeFormat, boolean>();
// A clock of 24 hours writes the hour as the short time of the language does.
function withHour(format: Intl.DateTimeFormatOptions, locale: string): Intl.DateTimeFormatOptions {
  if (!format.hour) return format;
  const writer = zonedWriter(locale, { timeStyle: "short", timeZone: "UTC" });
  let isPadded = midnight.get(writer);
  if (isPadded === undefined) {
    const early = writer.formatToParts(0);
    isPadded =
      (early.find(({ type }) => type === "hour")?.value.length ?? 0) > 1 &&
      !early.some(({ type }) => type === "dayPeriod");
    midnight.set(writer, isPadded);
  }
  return isPadded ? { ...format, hour: "2-digit" } : format;
}

/** A date as controls of the kind `fields`, one for each part of it and each mark between two, for
 * a platform that gives every part a room of its own. */
function fieldsOf({ of, format, fields }: Data, values: Data, locale: string) {
  const date = own(values, of);
  if (!date) return;
  const writer = zonedWriter(locale, { ...withHour(format, locale), timeZone: "UTC" });
  const long = !writer.resolvedOptions().hour12;
  return prepare("fields", {
    fields,
    long,
    parts: writer.formatToParts(date),
    language: languageOf(locale),
  });
}

function textOf(rule: Data, values: Data, locale: string) {
  if (rule.dated) return joined(rule, values, locale);
  const { of, join, capital } = rule;
  const date = own(values, of);
  const format = own(values, rule.override) ?? rule.format;
  if (!date) return;
  const writer = zonedWriter(locale, { ...withHour(format, locale), timeZone: "UTC" });
  // A range is written once, with what both ends share left out.
  const parts = () =>
    rule.range && join === undefined && values.end
      ? writer.formatRangeToParts(date, values.end)
      : writer.formatToParts(date);
  const spaced = prepare("written", {
    parts: parts(),
    join,
    language: languageOf(locale),
    narrow: Boolean(rule.narrow),
  });
  return capital ? spaced.charAt(0).toLocaleUpperCase(locale) + spaced.slice(1) : spaced;
}

const clockOf = (rule: Data, { hour, minute, is24Hour }: Data) =>
  prepare("clock", { ...rule, hour, minute, is24Hour });

const timeParts = (seconds: number) => prepare("parts", seconds);

function timerOf(names: Data, seconds: number, columns = "hms") {
  return prepareValue("timer", { names, columns, parts: timeParts(seconds) });
}

/** The wheels of a timer, whose columns start at nothing, and the name beside each. */
function timerWheels(
  { timer: usual, wheels }: Data,
  { seconds, columns = "hms", ...steps }: Data,
  locale: string,
) {
  const { columns: shown, labels } = prepare("timerRequests", { columns, seconds, wheels, usual });
  const found = wheelsOf(
    shown,
    { ...steps, selected: new Date(seconds * 1000), is24Hour: true },
    locale,
  );
  const names = steps.words?.timer;
  const widest = names?.widest ?? usual;
  for (const [column, request] of Object.entries<Data>(labels)) {
    found.slots[request.label] = [names ? names[column](request.value) : request.usual];
    found.slots[request.widest] = [widest[request.plural] ?? widest[column]];
  }
  return found;
}

/** The slots of the numbers that a control writes by itself, for a language whose digits (`zero`
 * is the first one) are not those of the look. */
function ownDigits(rule: Data, { words, is24Hour }: Data, { slots, numbers }: Data) {
  const zero = words?.zero;
  if (!zero) return {};
  return prepareValue("digits", {
    zero,
    days: rule.grid ? numbers.days : undefined,
    dial: numbers.hour !== undefined,
    long: is24Hour,
    hour: rule.clock ? slots.hour : undefined,
    minute: rule.clock ? slots.minute : undefined,
  });
}

/** The numbers of the days that the app does not allow, in the month on show and, under names of
 * their own, in the one after it. `undefined` when its code was not run for all of them. */
function closedNumbers(values: Data, months: [Date, string][]) {
  return prepare(
    "closedMonths",
    Object.fromEntries(
      months.map(([shown, prefix]) => [prefix, closedDays({ ...values, shown }) ?? null]),
    ),
  );
}

function fillGrid(found: Data, rule: Data, values: Data, { shown, grid, locale }: Data) {
  if (grid.days)
    Object.assign(
      found.numbers,
      daysOf({ ...values, shown, hasRows: rule.rows, isFilled: rule.weeks }),
    );
  const months: [Date, string][] = [[shown, ""]];
  // A calendar that goes on with the next month under this one.
  if (grid.next) {
    const next = following({ ...values, shown });
    months.push([next.shown, "next-"]);
    Object.assign(found.numbers, next.numbers);
    found.slots["next-month"] = [
      textOf(rule.texts.month, { ...values, shown: next.shown }, locale),
    ];
  }
  if (grid.closed) {
    const closed = closedNumbers(values, months);
    if (closed) Object.assign(found.numbers, closed);
    else found.open = ["allowed"];
  }
  if (grid.names)
    found.slots.weekdays = values.words?.weekdays
      ? prepare("weekNames", { names: values.words.weekdays, start: values.weekStart })
      : weekdayNames(values.weekStart ?? 0, locale, rule.weekdays);
  if (grid.around)
    Object.assign(
      found.slots,
      daysAround(shown, found.numbers, { weeks: rule.weeks, leads: rule.leads }),
    );
  // A calendar of whole weeks shows all days of its rows.
  if (grid.whole)
    Object.assign(found.slots, daysAround(shown, found.numbers, { weeks: found.numbers.rows }));
  if (grid.decorate) {
    found.numbers.decorated = 1;
    Object.assign(found.slots, decorationsOf(shown, values.decorations));
  }
}

// Repeated controls reuse immutable format instructions. Cache only the
// serialized request. Live dates, words and callbacks stay outside it.
const plans = new Map<string, Data>();
function start(request: Data) {
  const key = JSON.stringify(request);
  const known = plans.get(key);
  if (known !== undefined) return known;
  const plan = prepare("start", request);
  if (key.length > 1024) return plan;
  if (plans.size >= 256) plans.clear();
  plans.set(key, plan);
  return plan;
}

/** What `kind` of `look` shows for `values`: the dates `selected`, `end`, `shown`, `today`,
 * `first` and `last`, the time `hour` and `minute`, the timer's `seconds`, the `mode`.
 * A mode can be another kind of control. `open` names the values that do not say enough. `undefined` when the control has no such format or a needed value is missing. */
export function calendarFacts(
  { platform, look, kind, variant, locale = LOCALE }: Data,
  given: Data,
) {
  const { rule, weekSource, inputFormat } = start({
    group: `${platform}/${look}`,
    kind,
    variant,
    mode: given.mode,
    translated: !!given.words?.isTranslated,
    regional: !!given.weekLocale,
  });
  const end =
    given.end == null && given.interval != null
      ? prepare("end", {
          choice: given.choice,
          selected: instant(given.selected),
          interval: given.interval,
        })
      : undefined;
  const weekLocale = own({ locale, weekLocale: given.weekLocale }, weekSource);
  const values: Data = {
    ...given,
    end: given.end ?? (end === undefined ? undefined : new Date(end)),
    weekStart: given.weekStart ?? (weekLocale === undefined ? undefined : weekStartOf(weekLocale)),
  };
  if (given.week)
    Object.assign(values, weekOf(given.week, given.weekLocale ?? locale, values.weekStart));
  if (!rule) return;
  // Texts that a hand entered. Those that pass the check close the dialog, and nothing is left.
  const isChecked = rule.entered && values.entered;
  const entered =
    isChecked &&
    enteredFacts(
      rule.entered,
      values,
      inputFormat && zonedWriter(locale, { ...inputFormat, timeZone: "UTC" }),
    );
  if (isChecked && !entered) return;
  Object.assign(values, entered?.values);
  const selected = values.selected;
  // A calendar without a chosen date opens at today, or at the end of its range nearest to it.
  const shown = own(
    values,
    prepare("shown", {
      shown: instant(values.shown),
      selected: instant(selected),
      today: instant(values.today),
      first: instant(values.first),
      last: instant(values.last),
    }),
  );
  const slots: Data = {};
  const lengths: Record<string, number> = {};
  for (const [slot, text] of Object.entries<Data>(rule.texts ?? {})) {
    const written = text.fields
      ? fieldsOf(text, values, locale)
      : textOf(text, { ...values, shown }, locale);
    if (written === undefined) continue;
    slots[slot] = [written].flat();
    lengths[slot] = written.length;
  }
  const time =
    values.hour === undefined && selected
      ? { hour: selected.getUTCHours(), minute: selected.getUTCMinutes() }
      : values;
  const clock = values.words?.clock;
  const display = prepare("display", {
    rule,
    variant,
    lengths,
    entered: !!entered,
    range: !!(selected && values.end),
    shown: !!shown,
    allowed: !!values.allowed,
    weekStart: values.weekStart !== undefined,
    week: values.choice === "week",
    decorations: !!values.decorations,
    localized: locale !== LOCALE,
    hour: time.hour !== undefined,
    seconds: values.seconds !== undefined,
    empty: !!values.isEmpty,
    separator: clock?.separator,
    periodFirst: !!clock?.isPeriodFirst,
  });
  const found = display.header;
  found.slots = slots;
  fillGrid(found, rule, values, { shown, grid: display.grid, locale });
  appendParts(found, display, rule, values, time, locale);
  Object.assign(found.slots, ownDigits(rule, values, found));
  if (display.empty) for (const name of ["hour", "minute"]) delete found.slots[name];
  if (entered) {
    Object.assign(found.slots, entered.slots);
    if (display.states) found.states = display.states;
    else Object.assign(found.numbers, entered.numbers);
  }
  return found;
}

// Evaluate only the formatters selected by the rule, in their declared
// order. An unavailable part still fails before any partial merge.
function appendParts(
  found: Data,
  display: Data,
  rule: Data,
  values: Data,
  time: Data,
  locale: string,
) {
  const readers: Record<string, () => Data | undefined> = {
    years: () => yearsOf(rule.years, values, yearWriter(values.words?.dates, locale)) ?? {},
    clock() {
      const { separator, ...numbers } = display.marks;
      if (separator) found.slots.separator = separator;
      Object.assign(found.numbers, numbers);
      return clockOf(rule.clock, { is24Hour: values.is24Hour, minute: 0, ...time });
    },
    dateWheels: () => dateWheels(rule.wheels, values, locale),
    wheels() {
      const { hour, minute } = values;
      const selected =
        values.selected ??
        (hour === undefined ? undefined : ofFields({ year: 1970, hour, minute }));
      return wheelsOf(rule.wheels, { ...values, selected }, locale);
    },
    order() {
      Object.assign(found.numbers, placesOf(rule.order, locale));
      return {};
    },
    numbers: () => numbersAround(rule.numbers, values),
    timerWheels: () => timerWheels(rule, values, locale),
    timer: () => timerOf(rule.timer, values.seconds, values.columns),
  };
  const parts = display.parts.map((name: string) => readers[name]());
  for (const { slots, numbers, variant } of parts) {
    Object.assign(found.slots, slots);
    Object.assign(found.numbers, numbers);
    if (variant) found.variant = variant;
  }
}

const scalar = (kind: string) => (given: unknown) => prepare("scalar", { kind, given });
const readers: Record<string, (value: any, zone?: string) => any> = {
  date: (value, zone) => (value === null ? null : dateOf(value, zone)),
  dates: (list, zone) => {
    const dates = list.map((value: unknown) => dateOf(value, zone));
    return dates.includes(undefined) ? undefined : dates;
  },
  allowed: allowedDays,
  whole: scalar("whole"),
  optionalWhole: (value) => (value === null ? null : scalar("whole")(value)),
  step: scalar("step"),
  weekStart: scalar("weekStart"),
  boolean: (value) => (typeof value === "boolean" ? value : undefined),
  seconds: secondsOf,
  week: (value) => {
    if (value === null) return null;
    const { weekOfYear, yearForWeekOfYear } = value?.arguments ?? value ?? {};
    return prepare("scalar", { kind: "week", given: { weekOfYear, yearForWeekOfYear } });
  },
  decorations: (list, zone) => {
    if (!Array.isArray(list)) return;
    const entries = list.map(({ date, decoration }) => ({ date: dateOf(date, zone), decoration }));
    return entries.every(({ date, decoration }) => date && decoration) ? entries : undefined;
  },
  format: skeletonFields,
  mode: scalar("mode"),
  last: scalar("last"),
  entered: enteredTexts,
  optionalText: (value) => (value === null || typeof value === "string" ? value : undefined),
  locale: scalar("locale"),
  identity: (value) => value,
  text: (value) => (typeof value === "string" ? value : undefined),
};
const READ = Object.fromEntries(
  Object.entries<string>(prepare("readers", {})).map(([key, name]) => [key, readers[name]]),
);

/** The parts of an argument that holds several: a range of dates or a time of the day. */
export function calendarParts(name: string, value: any) {
  const fields = plan("calendarParts", {
    name,
    array: Array.isArray(value),
    null: value === null,
    args: name === "limits" && !!value?.arguments,
  });
  const read = (key: unknown) => {
    if (key === "self") return value;
    if (key === "head") return value[0] ?? null;
    if (key === "tail") return value.slice(1);
    if (key === null) return null;
    if (key === "0" || key === "1") return value[key];
    if (typeof key !== "string") return;
    return key === "minute" ? (value?.arguments?.minute ?? 0) : value?.arguments?.[key];
  };
  return Object.fromEntries(Object.entries(fields).map(([part, key]) => [part, read(key)]));
}

/** Whether a date control can read this value of an argument. */
export const isCalendarValue = (name: string, value: unknown) =>
  Object.entries(calendarParts(name, value)).every(
    ([part, one]) => READ[part]?.(one) !== undefined,
  );

/** What a control shows for the date arguments an application gives it, as `calendarFacts`. */
export function calendarOf(control: Data, given: Data) {
  const values: Data = {};
  for (const [name, value] of Object.entries(given))
    values[name] = READ[name](value, given.zone) ?? undefined;
  // A calendar that counts its months from zero gives the chosen day in three numbers.
  if (values.year !== undefined) {
    const { year, month, day } = values;
    values.selected = dateOf(plan("calendarDate", { year, month, day }));
  }
  return calendarFacts({ ...control, locale: values.locale }, values);
}
