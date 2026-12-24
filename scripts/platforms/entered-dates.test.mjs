import assert from "node:assert/strict";
import { test } from "node:test";
import { convertWidget } from "./input-proofs.mjs";
import { dateIn } from "../../adapters/native-map/entered-dates.mjs";

const day = (year, month, date) => ({ type: "DateTime", arguments: { year, month, day: date } });
const limits = { firstDate: day(2020, 1, 1), lastDate: day(2034, 12, 31) };
const shown = (type, args) => {
  const { control, slots = {}, open = [] } = convertWidget("flutter", { type: `material.${type}`, arguments: args });
  return { ...control, slots, open };
};
const input = "DatePickerEntryMode.input";
const oneDate = (entered, more) => shown("DatePickerDialog", { initialDate: day(2025, 1, 10), ...limits, initialEntryMode: input, entered, ...more });
const twoDates = (entered, more) => shown("DateRangePickerDialog", { initialDateRange: { type: "DateTimeRange", arguments: { start: day(2025, 1, 10), end: day(2025, 1, 16) } }, ...limits, initialEntryMode: input, entered, ...more });
const time = (more) => shown("TimePickerDialog", { initialTime: { type: "TimeOfDay", arguments: { hour: 7, minute: 5 } }, initialEntryMode: "TimePickerEntryMode.input", ...more });
const picked = (slots, ...names) => names.map((name) => slots[name]?.[0]);

test("a date that does not pass keeps its text and says what is wrong", () => {
  for (const [entered, says] of [["1/", "Invalid format."], ["02/30/2025", "Invalid format."], ["01/10/2019", "Out of range."]]) {
    const { slots, numbers } = oneDate(entered);
    assert.deepEqual(picked(slots, "headline", "text", "supporting-text"), ["Fri, Jan 10", entered, says]);
    assert.deepEqual(numbers, { error: 1 });
  }
});

test("the messages of the app take the place of the usual ones", () => {
  const own = { errorFormatText: "No date", errorInvalidText: "Not then", errorInvalidRangeText: "Turn it" };
  assert.deepEqual(picked(oneDate("1/", own).slots, "supporting-text"), ["No date"]);
  assert.deepEqual(picked(twoDates(["1/", "01/10/2019"], own).slots, "supporting-text", "supporting-text-end"), ["No date", "Not then"]);
  assert.deepEqual(picked(twoDates(["01/16/2025", "01/10/2025"], own).slots, "supporting-text"), ["Turn it"]);
  assert.deepEqual(picked(time({ entered: ["13", "05"], errorInvalidText: "No time" }).slots, "supporting-text"), ["No time"]);
});

test("the headline of a range follows the entered dates", () => {
  const { slots, numbers } = twoDates(["01/16/2025", "01/10/2025"]);
  assert.deepEqual(picked(slots, "headline", "supporting-text", "supporting-text-end"), ["Jan 16 – Jan 10, 2025", "Invalid range.", undefined]);
  assert.deepEqual(numbers, { error: 1 });
  assert.deepEqual(picked(twoDates(["1/", "01/16/2025"]).slots, "headline", "text", "text-end"), ["Date Range", "1/", "01/16/2025"]);
});

test("entered texts that pass close the dialog, so what it shows is not known", () => {
  assert.match(oneDate("01/11/2025").open.join(), /argument entered/);
  assert.match(time({ entered: ["12", "59"] }).open.join(), /argument entered/);
});

test("an hour fits the clock of its dialog", () => {
  const numbersOf = (hour, minute) => time({ entered: [hour, minute] }).numbers;
  assert.deepEqual(numbersOf("13", "05"), { "hour-error": 1 });
  assert.deepEqual(numbersOf("0", "60"), { "hour-error": 1, "minute-error": 1 });
  assert.deepEqual(numbersOf("7", ""), { "minute-error": 1 });
});

test("a time that starts empty has no numbers, and only fields can", () => {
  const { slots } = time({ emptyInitialInput: true });
  assert.deepEqual(picked(slots, "hour", "minute"), [undefined, undefined]);
  assert.deepEqual(picked(time({ emptyInitialInput: true, initialEntryMode: "TimePickerEntryMode.dial" }).slots, "hour"), ["7"]);
});

test("a field for a date that stands alone has the state of an error", () => {
  const { state, slots } = shown("InputDatePickerFormField", { initialDate: day(2025, 1, 10), ...limits, entered: "01/10/2019" });
  assert.deepEqual([state, ...picked(slots, "text", "supporting-text")], [["error"], "01/10/2019", "Out of range."]);
});

test("a calendar can open at its years, and a dialog with fields has none", () => {
  const years = { initialDate: day(2025, 1, 10), ...limits, initialCalendarMode: "DatePickerMode.year" };
  for (const type of ["CalendarDatePicker", "DatePickerDialog"]) {
    const { variant, slots, numbers } = shown(type, years);
    assert.deepEqual([variant, slots.years.length, slots.years[0], numbers.index], ["picking-year", 18, "2019", 6]);
  }
  assert.equal(shown("DatePickerDialog", { ...years, initialEntryMode: input }).variant, "input");
});

test("a text is a date in the order and with the marks of its language", () => {
  const writer = (locale) => new Intl.DateTimeFormat(locale, { year: "numeric", month: "numeric", day: "numeric", timeZone: "UTC" });
  const iso = (text, locale) => dateIn(text, writer(locale))?.toISOString().slice(0, 10);
  assert.equal(iso("10.1.2025", "de"), "2025-01-10");
  assert.equal(iso("1/10/2025", "en"), "2025-01-10");
  assert.equal(iso("1/10/2025", "de"), undefined);
  assert.equal(iso("2/29/2025", "en"), undefined);
});
