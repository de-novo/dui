import assert from "node:assert/strict";
import { test } from "node:test";
import { calendarFacts } from "./calendar-values.mjs";
import { numbersAround } from "./wheel-rows.mjs";

const at = (...fields) => new Date(Date.UTC(...fields));
const facts = (kind, values) => calendarFacts({ platform: "flutter", look: "cupertino", kind }, values);
const date = (values) => facts("date-picker", { mode: "date", ...values });

// Each fact is one the pictures of the host show: `date-picker+…-cupertino` and
// `time-picker+…-cupertino` in rules/controls/measured/flutter.v1.json.
test("the days a month does not have are on the wheel and cannot be chosen", () => {
  const { slots, numbers } = date({ selected: at(2025, 1, 1) });
  assert.deepEqual(slots.day, ["28", "29", "30", "31", "1", "2", "3", "4", "5"]);
  assert.deepEqual([numbers["day-row"], numbers["day-closed"], numbers["day-closed-end"]], [4, 1, 3]);
  // A line for each name: the font knows which is the widest.
  assert.deepEqual(slots["month-widest"][0].split("\n").slice(7, 10), ["August", "September", "October"]);
});

test("limits close the values around them, and years outside a range are not there", () => {
  const { numbers } = date({ selected: at(2025, 0, 10), first: at(2025, 0, 8), last: at(2025, 2, 5) });
  assert.deepEqual([numbers["month-closed-end"], numbers["month-closed-2"]], [3, 7]);
  assert.deepEqual([numbers["year-closed-end"], numbers["year-closed-2"]], [3, 5]);
  const { slots } = date({ selected: at(2025, 0, 10), firstYear: 2024, lastYear: 2026 });
  assert.deepEqual(slots.year, ["2024", "2025", "2026"]);
});

test("the hours go on into the afternoon, and the other half closes with its hour", () => {
  const limited = (last) => facts("date-picker", { mode: "time", selected: at(2025, 0, 10, 9, 30), first: at(2025, 0, 10, 8, 20), last });
  const { slots, numbers } = limited(at(2025, 0, 10, 14));
  assert.deepEqual(slots.hour, ["5", "6", "7", "8", "9", "10", "11", "12", "1"]);
  assert.deepEqual([numbers["hour-closed"], numbers["hour-closed-end"], numbers["hour-closed-2"]], [0, 2, undefined]);
  assert.equal(numbers["period-closed"], 1);
  assert.equal(limited(at(2025, 0, 10, 21, 15)).numbers["period-closed"], undefined);
});

test("a timer starts at nothing and goes in the steps of its intervals", () => {
  const { slots, numbers } = facts("time-picker", { seconds: 3920, minuteStep: 5, secondStep: 10 });
  assert.deepEqual(slots.hour, ["0", "1", "2", "3", "4", "5"]);
  assert.equal(numbers["hour-row"], 1);
  assert.deepEqual(slots.minute, ["45", "50", "55", "0", "5", "10", "15", "20", "25"]);
  assert.deepEqual(slots["hour-label"], ["hour"]);
  const short = facts("time-picker", { seconds: 320, columns: "hm" }).slots;
  assert.deepEqual([short["hour-label"], short.second], [["hours"], undefined]);
});

// The rules of Android's own wheels, as rules/input/calendar-formats.v1.json names their source.
test("a wheel of only the days of the month ends at the limit that is chosen", () => {
  const wheels = (values) => calendarFacts({ platform: "android", look: "android-views", kind: "date-picker", variant: "spinner" }, values);
  const { slots, numbers } = wheels({ selected: at(2026, 3, 30) });
  assert.deepEqual(slots.day, ["29", "30", "01"]);
  assert.deepEqual(slots.month, ["Mar", "Apr", "May"]);
  assert.equal(numbers["day-row"], 1);
  const first = wheels({ selected: at(2026, 0, 1), first: at(2026, 0, 1) });
  assert.deepEqual([first.slots.month, first.slots.day, first.slots.year], [["Jan", "Feb"], ["01", "02"], ["2026", "2027"]]);
  assert.equal(first.numbers["month-row"], 0);
  assert.deepEqual(wheels({ selected: at(2100, 5, 4) }).slots.year, ["2099", "2100"]);
});

test("the wheels of a date stand in the order of the language", () => {
  const places = (locale) => {
    const { numbers } = calendarFacts({ platform: "android", look: "android-views", kind: "date-picker", variant: "spinner", locale }, { selected: at(2026, 3, 15) });
    return ["year", "month", "day"].map((name) => numbers[`${name}-place`]);
  };
  assert.deepEqual(places(), [undefined, undefined, undefined]);
  assert.deepEqual(places("en-GB"), [2, 1, 0]);
  assert.deepEqual(places("ko-KR"), [0, 1, 2]);
});

test("a time without a date turns the wheels of a clock", () => {
  const wheels = (values) => calendarFacts({ platform: "android", look: "android-views", kind: "time-picker", variant: "spinner" }, values);
  const { slots, numbers } = wheels({ hour: 12, minute: 0 });
  assert.deepEqual([slots.hour, slots.minute, slots.period], [["11", "12", "1"], ["59", "00", "01"], ["AM", "PM"]]);
  assert.equal(numbers["period-row"], 1);
  const whole = wheels({ hour: 9, minute: 41, is24Hour: true });
  assert.deepEqual([whole.slots.hour, whole.slots.period], [["08", "09", "10"], undefined]);
  assert.deepEqual(wheels({}).slots, {});
});

const three = { side: 3, digits: 2 };

test("a wheel of numbers has no ends", () => {
  assert.deepEqual(numbersAround(three, { count: 24, chosen: 23 }), { slots: { content: ["20", "21", "22", "23", "00", "01", "02"] }, numbers: { index: 3 } });
  assert.deepEqual(numbersAround({ side: 1, digits: 2 }, { count: 2 }).slots.content, ["01", "00", "01"]);
});

test("a number that the wheel does not have gives no rows", () => {
  for (const values of [{}, { count: 0 }, { count: 5, chosen: 5 }]) assert.deepEqual(numbersAround(three, values), { slots: {}, numbers: {} });
});
