import assert from "node:assert/strict";
import { test } from "node:test";
import { calendarFacts } from "./calendar-values.mjs";

const at = (...fields) => new Date(Date.UTC(...fields));
const facts = (kind, values) => calendarFacts({ platform: "flutter", look: "cupertino", kind }, values);
const date = (values) => facts("date-picker", { mode: "date", ...values });

// Each fact is one the pictures of the host show: `date-picker+…-cupertino` and
// `time-picker+…-cupertino` in rules/controls/measured/flutter.v1.json.
test("the days a month does not have are on the wheel and cannot be chosen", () => {
  const { slots, numbers } = date({ selected: at(2025, 1, 1) });
  assert.deepEqual(slots.day, ["28", "29", "30", "31", "1", "2", "3", "4", "5"]);
  assert.deepEqual([numbers["day-row"], numbers["day-closed"], numbers["day-closed-end"]], [4, 1, 3]);
  assert.deepEqual(slots["month-widest"], ["September"]);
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
