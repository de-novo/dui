// Rust selects rows and their presentation. Only Intl and Date operate
// on locale-specific text and the host's UTC year boundaries.
import { instant, prepare, zonedWriter, yearOf } from "./calendar-interop.mts";

type Data = Record<string, any>;
type Column = { rows: number; of?: string };
type Columns = Record<string, Column>;
type NumberForm = { literal?: string; digits?: number; prefix?: string; suffix?: string };

function numberWriter(form: NumberForm, locale: string) {
  let writer: Intl.NumberFormat | undefined;
  return (value: number) => {
    if (form.literal !== undefined) return form.literal;
    writer ??= new Intl.NumberFormat(locale, {
      minimumIntegerDigits: form.digits,
      useGrouping: false,
    });
    return (form.prefix ?? "") + writer.format(value) + (form.suffix ?? "");
  };
}

export const yearWriter = (forms: Data | undefined, locale: string) =>
  forms ? numberWriter(prepare("yearText", { year: forms.year }), locale) : String;

export function numbersAround({ side, digits }: Data, { count, chosen = 0 }: Data) {
  return prepare("numbers", { side, digits, count, chosen }) ?? { slots: {}, numbers: {} };
}

export function placesOf(format: Intl.DateTimeFormatOptions, locale: string) {
  const types = zonedWriter(locale, format)
    .formatToParts(0)
    .map((part) => part.type);
  return prepare("places", { format, types });
}

// Date.UTC also handles years 0..99 specially. Obtain boundaries from
// that same service before Rust selects the visible rows and closed runs.
function boundaries(columns: Columns, selected: Date) {
  const year = selected.getUTCFullYear();
  const month = selected.getUTCMonth();
  const day = selected.getUTCDate();
  const years: Record<number, number> = {};
  let months;
  for (const [name, { of = name, rows }] of Object.entries(columns)) {
    if (of === "month") months = Array.from({ length: 13 }, (_, at) => Date.UTC(year, at));
    if (of === "year") {
      for (let at = -rows; at <= rows + 1; at++) years[year + at] = Date.UTC(year + at, 0);
    }
  }
  return {
    year,
    month,
    day,
    years,
    months,
    selected: instant(selected),
    start: Date.UTC(year, month),
    days: new Date(Date.UTC(year, month + 1, 0)).getUTCDate(),
    midnight: Date.UTC(year, month, day),
    hour: selected.getUTCHours(),
    minute: selected.getUTCMinutes(),
    second: selected.getUTCSeconds(),
  };
}

function dateWriter(style: Data, locale: string) {
  if (style.months)
    return (time: number) => {
      const word = style.months[new Date(time).getUTCMonth()];
      return style.capital ? word.charAt(0).toLocaleUpperCase(locale) + word.slice(1) : word;
    };
  const writer = zonedWriter(locale, { ...style.format, timeZone: "UTC" });
  return (time: number) =>
    style.join === undefined
      ? writer.format(time)
      : writer
          .formatToParts(time)
          .filter(({ type }) => type !== "literal")
          .map(({ value }) => value)
          .join(style.join);
}

export function wheelsOf(columns: Columns, values: Data, locale: string) {
  const {
    selected,
    first,
    last,
    today,
    firstYear,
    lastYear,
    words,
    minuteStep,
    secondStep,
    is24Hour,
  } = values;
  if (!selected) return { slots: {}, numbers: {} };
  const {
    slots: rows,
    styles,
    numbers,
  } = prepare("wheelText", {
    ...boundaries(columns, selected),
    columns,
    minuteStep,
    secondStep,
    is24Hour,
    first: instant(first),
    last: instant(last),
    fromYear: yearOf(first),
    toYear: yearOf(last),
    firstYear,
    lastYear,
    today: words?.today ? instant(today) : undefined,
    periods: words?.periods,
    forms: words?.wheels,
  });
  const slots: Record<string, string[]> = {};
  for (const name of Object.keys(rows)) {
    const style = styles[name];
    const column = rows[name];
    if (style.number) slots[name] = column.map(numberWriter(style.number, locale));
    else if (style.pad) slots[name] = column.map((n: number) => String(n).padStart(style.pad, "0"));
    else if (style.format || style.months) {
      const write = dateWriter(style, locale);
      slots[name] = column.map((value: number | "today") =>
        value === "today" ? words.today : write(value),
      );
      if (style.widest) {
        // Measure all distinct names using the converter's reference year.
        const samples = Array.from({ length: 12 }, (_, month) => write(Date.UTC(2018, month, 25)));
        slots[style.widest] = [[...new Set(samples)].join("\n")];
      }
    } else slots[name] = column;
  }
  return { slots, numbers };
}

const isDayLong = (locale: string) =>
  ["h23", "h24"].includes(
    zonedWriter(locale, { hour: "numeric" }).resolvedOptions().hourCycle ?? "",
  );

export function dateWheels(
  { side, columns, units }: Data,
  { selected, seconds, is24Hour }: Data,
  locale: string,
) {
  const date = units ? seconds !== undefined && new Date(seconds * 1000) : selected;
  if (!date) return { slots: {}, numbers: {} };
  const isLong = Boolean(units) || (is24Hour ?? isDayLong(locale));
  const rules = prepare("wheelRules", { columns, side });
  const { slots } = wheelsOf(rules, { selected: date, is24Hour: isLong }, locale);
  return prepare("named", {
    columns,
    side,
    units,
    slots,
    hour: date.getUTCHours(),
    is24Hour: isLong,
  });
}
