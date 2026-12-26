// The rows a wheel of a date or time picker shows: the chosen value between those around it,
// as rules/input/calendar-formats.v1.json says for the platform (`wheels`).

import { instant, prepare, yearOf } from "./calendar-rust.mjs";

const written = (number, digits = 1) => String(number).padStart(digits, "0");

function textIn({ format, join }, locale) {
  const writer = new Intl.DateTimeFormat(locale, { ...format, timeZone: "UTC" });
  if (join === undefined) return (time) => writer.format(time);
  return (time) => writer.formatToParts(time).filter(({ type }) => type !== "literal").map(({ value }) => value).join(join);
}

/** How the parts of a date are written: by the format of the column, or as a language that has
 * forms of its own for them says (`forms`): the months in a date and by themselves, and what
 * stands around the number of a day (`{}`, or `{2}` with two digits) and a year. */
export function writerFor({ text, digits = 1, forms, isAlone }, locale) {
  const number = (value, size) => (forms ? new Intl.NumberFormat(locale, { minimumIntegerDigits: size, useGrouping: false }).format(value) : written(value, size));
  const around = (pattern = "{}", value) => pattern.replace(/\{(\d?)\}/, (_, size) => number(value, Number(size || 1)));
  const months = isAlone ? (forms?.monthsAlone ?? forms?.months) : forms?.months;
  const capital = (word) => (isAlone ? word.charAt(0).toLocaleUpperCase(locale) + word.slice(1) : word);
  return {
    number: (value) => number(value, digits),
    // The hours of a language with forms have two digits, and others only in a day of 24 hours.
    hour: (value, isLong) => number(value, forms ? 2 : isLong ? digits : 1),
    day: (value) => (forms ? around(forms.day, value) : number(value, digits)),
    year: (value) => around(forms?.year, value),
    month: (time) => (months ? capital(months[new Date(time).getUTCMonth()]) : text(time)),
  };
}

/** All names of the months, or one date in each, on lines of their own: a column is as wide as
 * the widest of them (`CupertinoDatePicker.getColumnWidth`), and which one that is, only the
 * font knows. */
const oneInEachMonth = (text) => [...new Set(Array.from({ length: 12 }, (_, month) => text(Date.UTC(2018, month, 25))))].join("\n");

/** The rows of a wheel of the numbers from zero up to `count`, `side` on each side of the chosen
 * one. It has no ends: the last number stands above the first one. */
export function numbersAround({ side, digits }, { count, chosen = 0 }) {
  return prepare("numbers", { side, digits, count, chosen }) ?? { slots: {}, numbers: {} };
}

/** Where each wheel stands among the others, as `NAME-place`, in the order in which the language
 * writes a date in `format`. */
export function placesOf(format, locale) {
  const written = new Intl.DateTimeFormat(locale, format).formatToParts(new Date(0));
  const names = written.map(({ type }) => type).filter((type) => Object.hasOwn(format, type));
  return Object.fromEntries(names.map((name, at) => [`${name}-place`, at]));
}

// Date.UTC also handles years 0..99 specially. Obtain boundaries from
// that same service before Rust selects the visible rows and closed runs.
function boundaries(columns, selected) {
  const year = yearOf(selected);
  const month = selected.getUTCMonth();
  const day = selected.getUTCDate();
  const years = {};
  let months;
  for (const [name, { of = name, rows }] of Object.entries(columns)) {
    if (of === "month") months = Array.from({ length: 13 }, (_, at) => Date.UTC(year, at));
    if (of === "year") {
      for (let at = -rows; at <= rows + 1; at++) years[year + at] = Date.UTC(year + at, 0);
    }
  }
  return {
    year, month, day, years, months, selected: instant(selected),
    start: Date.UTC(year, month), days: new Date(Date.UTC(year, month + 1, 0)).getUTCDate(),
    midnight: Date.UTC(year, month, day), hour: selected.getUTCHours(),
    minute: selected.getUTCMinutes(), second: selected.getUTCSeconds(),
  };
}

function label(of, write, text, words, is24Hour) {
  if (of === "date") return (value) => value === "today" ? words.today : text(value);
  if (of === "hour") return (value) => write.hour(value, is24Hour);
  if (of === "period") return (value) => (words?.periods ?? ["AM", "PM"])[value];
  return write[of] ?? write.number;
}

/** Format the visible rows. Rust computes the selected row and the runs
 * of unavailable rows against the same UTC limits as the date columns. */
export function wheelsOf(columns, values, locale) {
  const { selected, first, last, today, firstYear, lastYear, words, minuteStep, secondStep, is24Hour } = values;
  if (!selected) return { slots: {}, numbers: {} };
  const { slots: rows, numbers } = prepare("wheels", {
    ...boundaries(columns, selected), columns, minuteStep, secondStep, is24Hour,
    first: instant(first), last: instant(last), fromYear: yearOf(first), toYear: yearOf(last),
    firstYear, lastYear, today: words?.today ? instant(today) : undefined, periods: words?.periods,
  });
  const slots = {};
  for (const [name, values] of Object.entries(rows)) {
    const { of = name, format, join, digits, fixed } = columns[name];
    const forms = words?.wheels;
    const text = format && textIn(forms ? { format } : { format, join }, locale);
    const write = writerFor({ text, digits, forms, isAlone: !columns.day }, locale);
    slots[name] = values.map(label(of, write, text, words, is24Hour));
    if (text && !fixed) slots[`${name}-widest`] = [oneInEachMonth(of === "month" ? write.month : text)];
  }
  return { slots, numbers };
}

const isDayLong = (locale) => ["h23", "h24"].includes(new Intl.DateTimeFormat(locale, { hour: "numeric" }).resolvedOptions().hourCycle);

// The column of rows that each wheel shows.
const WHEELS = {
  month: { of: "month", format: { month: "long" } },
  day: { of: "day" },
  year: { of: "year" },
  weekday: { of: "date", format: { weekday: "short" } },
  date: { of: "date", format: { month: "short", day: "numeric" } },
  hour: { of: "hour", digits: 2 },
  minute: { of: "minute", digits: 2 },
  // The parts of a length of time, which starts at zero on the first day of 1970.
  hours: { of: "hour" },
  minutes: { of: "minute" },
};

/** The slots and numbers of the wheels `columns` names, by their slot: `side` entries on each
 * side of the chosen one. The half of the day has two entries, and a day of 24 hours none.
 * `units` are the words beside the wheels of a length of time. */
export function dateWheels({ side, columns, units }, { selected, seconds, is24Hour }, locale) {
  const date = units ? seconds !== undefined && new Date(seconds * 1000) : selected;
  if (!date) return { slots: {}, numbers: {} };
  const isLong = Boolean(units) || (is24Hour ?? isDayLong(locale));
  const rules = Object.fromEntries(Object.values(columns)
    .filter((name) => name !== "period")
    .map((name) => [name, { ...WHEELS[name], rows: side }]));
  const { slots } = wheelsOf(rules, { selected: date, is24Hour: isLong }, locale);
  return prepare("named", { columns, side, units, slots, hour: date.getUTCHours(), is24Hour: isLong });
}
