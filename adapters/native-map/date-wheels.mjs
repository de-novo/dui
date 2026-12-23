// The rolling wheels of a date or time picker: the chosen value of each with the ones above
// and below it. Everything counts in UTC, as in calendar-values.mjs.
import { DAY } from "./calendar-weeks.mjs";

const dayAfter = (date, step) => new Date(date.getTime() + step * DAY);
/** The number `step` places on in a wheel without ends that runs from `first` to `last`. */
const around = (value, step, first, last) => {
  const count = last - first + 1;
  return ((((value - first + step) % count) + count) % count) + first;
};
const isDayLong = (locale) => ["h23", "h24"].includes(new Intl.DateTimeFormat(locale, { hour: "numeric" }).resolvedOptions().hourCycle);
const padded = (number) => String(number).padStart(2, "0");

const written = (format) => ({ date, step, locale }) =>
  new Intl.DateTimeFormat(locale, { ...format, timeZone: "UTC" }).format(dayAfter(date, step));

// What stands in a wheel `step` places after the chosen value. A day of the month runs to 31
// in every month.
const ENTRY = {
  month: ({ date, step, locale }) =>
    new Intl.DateTimeFormat(locale, { month: "long", timeZone: "UTC" }).format(new Date(Date.UTC(2000, date.getUTCMonth() + step, 1))),
  day: ({ date, step }) => String(around(date.getUTCDate(), step, 1, 31)),
  year: ({ date, step }) => String(date.getUTCFullYear() + step),
  weekday: written({ weekday: "short" }),
  date: written({ month: "short", day: "numeric" }),
  hour: ({ date, step, isLong }) => (isLong ? padded(around(date.getUTCHours(), step, 0, 23)) : String(around(date.getUTCHours() % 12 || 12, step, 1, 12))),
  minute: ({ date, step }) => padded(around(date.getUTCMinutes(), step, 0, 59)),
  // The parts of a length of time, which starts at zero on the first day of 1970.
  hours: ({ date, step }) => String(around(date.getUTCHours(), step, 0, 23)),
  minutes: ({ date, step }) => String(around(date.getUTCMinutes(), step, 0, 59)),
};

/** The slots and numbers of the wheels `columns` names, by their slot: `side` entries on each
 * side of the chosen one. The half of the day has two entries, and a day of 24 hours none.
 * `units` are the words beside the wheels of a length of time. */
export function dateWheels({ side, columns, units }, { selected, seconds, is24Hour }, locale) {
  const date = units ? seconds !== undefined && new Date(seconds * 1000) : selected;
  if (!date) return { slots: {}, numbers: {} };
  const isLong = is24Hour ?? isDayLong(locale);
  const slots = {};
  const numbers = {};
  for (const [slot, name] of Object.entries(columns)) {
    if (name === "period") {
      if (isLong) continue;
      slots[`${slot}-wheel`] = ["AM", "PM"];
      numbers.period = date.getUTCHours() < 12 ? 0 : 1;
      continue;
    }
    slots[`${slot}-wheel`] = Array.from({ length: 2 * side + 1 }, (_, at) => ENTRY[name]({ date, step: at - side, locale, isLong }));
  }
  for (const [slot, words] of Object.entries(units ?? {})) {
    const value = Number(slots[`${slot}-wheel`][side]);
    slots[`${slot}-unit`] = [value === 1 ? words.one : words.other];
  }
  return { slots, numbers };
}
