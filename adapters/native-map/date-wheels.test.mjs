import assert from "node:assert/strict";
import test from "node:test";
import { calendarFacts } from "./calendar-values.mjs";

const wheels = (values, locale) => calendarFacts({ platform: "ios", look: "uikit", kind: "date-picker", variant: "wheels", locale }, values);
const at = (text) => new Date(`${text}Z`);

test("a wheel without ends goes on with its first value", () => {
  const { slots } = wheels({ selected: at("2026-01-02T12:58"), mode: "date" });
  assert.deepEqual(slots["month-wheel"], ["September", "October", "November", "December", "January", "February", "March", "April", "May"]);
  // The day runs to 31 in every month.
  assert.deepEqual(slots["day-wheel"], ["29", "30", "31", "1", "2", "3", "4", "5", "6"]);
  assert.deepEqual(slots["year-wheel"].slice(3, 6), ["2025", "2026", "2027"]);
});

test("a list of modes shows the wheels of both at once", () => {
  const { slots, numbers } = wheels({ selected: at("2026-01-02T12:58"), mode: ["date", "hourAndMinute"] });
  assert.deepEqual(Object.keys(slots), ["weekday-wheel", "date-wheel", "hour-wheel", "minute-wheel", "period-wheel"]);
  assert.deepEqual(slots["date-wheel"].slice(3, 6), ["Jan 1", "Jan 2", "Jan 3"]);
  assert.deepEqual(slots["hour-wheel"].slice(3, 6), ["11", "12", "1"]);
  assert.deepEqual(slots["minute-wheel"].slice(3, 7), ["57", "58", "59", "00"]);
  assert.equal(numbers.period, 1);
});

test("a language with 24 hours has no wheel for the half of the day", () => {
  const { slots, numbers } = wheels({ selected: at("2026-01-02T00:05"), mode: "time" }, "de-DE");
  assert.deepEqual(slots["hour-wheel"].slice(3, 6), ["23", "00", "01"]);
  assert.equal(slots["period-wheel"], undefined);
  assert.deepEqual(numbers, {});
});

test("a length of time has its words beside the wheels", () => {
  const { slots } = wheels({ seconds: 3900, mode: "countDownTimer" });
  assert.equal(slots["hour-wheel"][4], "1");
  assert.equal(slots["minute-wheel"][4], "5");
  assert.deepEqual([slots["hour-unit"], slots["minute-unit"]], [["hour"], ["min"]]);
  assert.deepEqual(wheels({ mode: "countDownTimer" }).slots, {});
});
