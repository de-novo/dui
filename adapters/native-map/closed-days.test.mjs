import assert from "node:assert/strict";
import { test } from "node:test";

import { controlTree } from "./controls.mjs";

const location = { file: "Main.kt", line: 1, column: 1, start: 0, end: 1 };
const daysOf = (month, count, isOpen) => Object.fromEntries(Array.from({ length: count }, (_, at) => [`${month}-${String(at + 1).padStart(2, "0")}`, isOpen(at + 1)]));
const august = daysOf("2023-08", 31, (day) => ![3, 17].includes(day));

/** The closed days that a picker shows, and what stays open. */
function shown(type, selectableDates, state = { selectedDateMillis: Date.UTC(2023, 7, 17) }) {
  const { control, unresolvedStyle = [] } = controlTree({ platform: "compose", type, arguments: { state: { type: `${type}State`, arguments: { ...state, selectableDates } } }, location }, () => ({}));
  const closed = Object.entries(control.numbers).filter(([name]) => name.includes("closed"));
  return { closed: Object.fromEntries(closed), open: unresolvedStyle.map(({ reason }) => reason) };
}
const code = (days, years) => ({ type: "Allowed", arguments: { ...(days && { isSelectableDate: { result: days } }), ...(years && { isSelectableYear: { result: years } }) } });

test("a calendar shows the days that the code of the app does not allow", () => {
  assert.deepEqual(shown("DatePicker", code(august)), { closed: { closed: 2, "closed-2": 16 }, open: [] });
  assert.equal(Object.keys(shown("DatePicker", code(august, { 2023: false })).closed).length, 31);
  assert.deepEqual(shown("DatePicker", code(undefined, { 2023: true })), { closed: {}, open: [] });
  assert.deepEqual(shown("DatePicker", "DatePickerDefaults.AllDates"), { closed: {}, open: [] });
});

test("a range asks for the days of both months on show", () => {
  const state = { selectedStartDateMillis: Date.UTC(2023, 7, 17) };
  const september = daysOf("2023-09", 30, (day) => day !== 1);
  assert.deepEqual(shown("DateRangePicker", code({ ...august, ...september }), state), { closed: { closed: 2, "closed-2": 16, "next-closed": 0 }, open: [] });
  assert.equal(shown("DateRangePicker", code(august), state).open.length, 1);
});

test("days that the code was not run for stay open", () => {
  assert.deepEqual(shown("DatePicker", code({ "2023-08-01": false })), { closed: {}, open: ["What the code in selectableDates of DatePicker returns is not known"] });
  assert.equal(shown("DatePicker", { type: "WeekDays" }).open.length, 1);
});
