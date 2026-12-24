// The rows a wheel of a date or time picker shows: the chosen value between those around it,
// as rules/input/calendar-formats.v1.json says for the platform (`wheels`).

const DAY = 86400000;
const around = (value, size) => ((value % size) + size) % size;
const written = (number, digits = 1) => String(number).padStart(digits, "0");

/** The fields of a date in UTC, in the order `Date.UTC` takes them. */
const fieldsOf = (date) => [
  date.getUTCFullYear(), date.getUTCMonth(), date.getUTCDate(), date.getUTCHours(), date.getUTCMinutes(), date.getUTCSeconds(),
];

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

// What stands `step` rows from the chosen one in each column: its text and the moments
// `[from, to)` it stands for. A row past the end of a column has none.
const COLUMNS = {
  month: ({ fields: [year, month], write, isPast }, step) => {
    if (isPast(step)) return;
    const at = around(month + step, 12);
    return { text: write.month(Date.UTC(year, at)), from: Date.UTC(year, at), to: Date.UTC(year, at + 1) };
  },
  // A month shows the days it does not have too, unless the wheel is as long as the month.
  day: ({ fields: [year, month, day], length, isPast, write }, step) => {
    if (isPast(step)) return;
    const at = around(day - 1 + step, length === "month" ? new Date(Date.UTC(year, month + 1, 0)).getUTCDate() : 31) + 1;
    const from = Date.UTC(year, month, at);
    return { text: write.day(at), from, to: from + DAY, isMissing: new Date(from).getUTCMonth() !== month };
  },
  year: ({ fields: [year], firstYear = 1, lastYear = Infinity, write }, step) => {
    const at = year + step;
    return at < firstYear || at > lastYear ? undefined : { text: write.year(at), from: Date.UTC(at, 0), to: Date.UTC(at + 1, 0) };
  },
  date: ({ fields: [year, month, day], text, isOpen, today, words }, step) => {
    const from = Date.UTC(year, month, day + step);
    const isToday = words?.today && today && from <= today.getTime() && today.getTime() < from + DAY;
    const row = { text: isToday ? words.today : text(from), from, to: from + DAY };
    return isOpen(row) ? row : undefined;
  },
  hour: ({ fields: [year, month, day, hour], is24Hour, ends, write }, step) => {
    if (ends && (hour + step < 0 || hour + step > 23)) return;
    const at = around(hour + step, 24);
    const from = Date.UTC(year, month, day, at);
    return { text: write.hour(is24Hour ? at : at % 12 || 12, is24Hour), from, to: from + 3600000 };
  },
  minute: ({ fields: [year, month, day, hour, minute], minuteStep = 1, write }, step) => {
    const at = around(minute + step * minuteStep, 60);
    const from = Date.UTC(year, month, day, hour, at);
    return { text: write.number(at), from, to: from + 60000 };
  },
  second: ({ fields: [year, month, day, hour, minute, second], secondStep = 1, write }, step) => {
    const at = around(second + step * secondStep, 60);
    const from = Date.UTC(year, month, day, hour, minute, at);
    return { text: write.number(at), from, to: from + 1000 };
  },
  // The two halves of the day, each for the same hour in it.
  period: ({ fields: [year, month, day, hour], is24Hour, words }, step) => {
    const half = Math.floor(hour / 12) + step;
    if (is24Hour || half < 0 || half > 1) return;
    const from = Date.UTC(year, month, day, (hour % 12) + half * 12);
    return { text: (words?.periods ?? ["AM", "PM"])[half], from, to: from + 3600000 };
  },
};

/** The first and the last row of each run of rows that cannot be chosen. */
function closedRuns(rows, isOpen) {
  const runs = [];
  rows.forEach((row, at) => {
    if (isOpen(row)) return;
    if (runs.at(-1)?.[1] === at - 1) runs.at(-1)[1] = at;
    else runs.push([at, at]);
  });
  return runs;
}

/** All names of the months, or one date in each, on lines of their own: a column is as wide as
 * the widest of them (`CupertinoDatePicker.getColumnWidth`), and which one that is, only the
 * font knows. */
const oneInEachMonth = (text) => [...new Set(Array.from({ length: 12 }, (_, month) => text(Date.UTC(2018, month, 25))))].join("\n");

/** The first and the last year of a wheel with years of its own, which the limits replace. */
const yearsWithin = (years, { first, last }) => years && { firstYear: first?.getUTCFullYear() ?? years[0], lastYear: last?.getUTCFullYear() ?? years[1] };

/** The rows of a wheel of the numbers from zero up to `count`, `side` on each side of the chosen
 * one. It has no ends: the last number stands above the first one. */
export function numbersAround({ side, digits }, { count, chosen = 0 }) {
  if (!(count > 0) || chosen < 0 || chosen >= count) return { slots: {}, numbers: {} };
  const rows = Array.from({ length: 2 * side + 1 }, (_, at) => (((chosen - side + at) % count) + count) % count);
  return { slots: { content: rows.map((row) => String(row).padStart(digits, "0")) }, numbers: { index: side } };
}

/** Where each wheel stands among the others, as `NAME-place`, in the order in which the language
 * writes a date in `format`. */
export function placesOf(format, locale) {
  const written = new Intl.DateTimeFormat(locale, format).formatToParts(new Date(0));
  const names = written.map(({ type }) => type).filter((type) => Object.hasOwn(format, type));
  return Object.fromEntries(names.map((name, at) => [`${name}-place`, at]));
}

/** The rows of each of the `columns`, each of its own kind or of the kind `of`, around the date `selected`, within `first` and `last`,
 * the years `firstYear` to `lastYear` and in steps of `minuteStep` and `secondStep`. The
 * numbers name the chosen row (`<column>-row`) and the runs of rows that cannot be chosen
 * (`<column>-closed` to `<column>-closed-end`, then `<column>-closed-2`). */
export function wheelsOf(columns, { selected, first, last, ...values }, locale) {
  const found = { slots: {}, numbers: {} };
  if (!selected) return found;
  const isSameDay = (one) => one && Math.floor(one / DAY) === Math.floor(selected / DAY);
  const isOpen = ({ from, to, isMissing }) => !isMissing && !(first >= to) && !(last < from);
  for (const [name, { of = name, rows: reach, format, join, digits, ends, stops, length, years, fixed }] of Object.entries(columns)) {
    const forms = values.words?.wheels;
    const text = format && textIn(forms ? { format } : { format, join }, locale);
    const write = writerFor({ text, digits, forms, isAlone: !columns.day }, locale);
    // A wheel that `stops` has nothing before the first day of all, or after the last one.
    const isPast = (step) => stops === true && ((step < 0 && isSameDay(first)) || (step > 0 && isSameDay(last)));
    const chosen = { ...yearsWithin(years, { first, last }), ...values, fields: fieldsOf(selected), text: of === "month" ? write.month : text, isOpen, isPast, ends, length, write };
    const steps = Array.from({ length: 2 * reach + 1 }, (_, at) => at - reach);
    const rows = steps.map((step) => ({ step, ...COLUMNS[of](chosen, step) })).filter((row) => row.text !== undefined);
    if (!rows.length) continue;
    found.slots[name] = rows.map((row) => row.text);
    if (text && !fixed) found.slots[`${name}-widest`] = [oneInEachMonth(chosen.text)];
    found.numbers[`${name}-row`] = rows.findIndex(({ step }) => step === 0);
    closedRuns(rows, isOpen).forEach(([from, to], at) => {
      const run = `${name}-closed${at ? `-${at + 1}` : ""}`;
      found.numbers[run] = from;
      found.numbers[`${run}-end`] = to;
    });
  }
  return found;
}
