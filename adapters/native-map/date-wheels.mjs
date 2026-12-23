// The rolling wheels of UIDatePicker: the rows of wheel-rows.mjs under the slots the look of the
// picker has, and the words beside the wheels of a length of time.
import { wheelsOf } from "./wheel-rows.mjs";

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
  const slots = {};
  const numbers = {};
  for (const [slot, name] of Object.entries(columns)) {
    if (name === "period") {
      if (isLong) continue;
      slots[`${slot}-wheel`] = ["AM", "PM"];
      numbers.period = date.getUTCHours() < 12 ? 0 : 1;
      continue;
    }
    // The wheels turn on past the dates that can be chosen.
    slots[`${slot}-wheel`] = wheelsOf({ [name]: { ...WHEELS[name], rows: side } }, { selected: date, is24Hour: isLong }, locale).slots[name];
  }
  for (const [slot, words] of Object.entries(units ?? {})) {
    const value = Number(slots[`${slot}-wheel`][side]);
    slots[`${slot}-unit`] = [value === 1 ? words.one : words.other];
  }
  return { slots, numbers };
}
