import assert from "node:assert/strict";
import test from "node:test";
import { calendarFacts, calendarOf, dateOf, isCalendarValue, secondsOf } from "./calendar-values.mjs";
import { daysOf, weekOf } from "./calendar-weeks.mjs";
import { closedDays } from "./closed-days.mjs";
import { dateIn } from "./entered-dates.mjs";
import { wheelsOf } from "./wheel-rows.mjs";
import { yearsOf } from "./year-list.mjs";

const at = (day) => new Date(day);
const picker = { platform: "flutter", look: "flutter", kind: "date-picker" };

test("a local time keeps its fields and only an instant crosses the daylight saving gap", () => {
  const local = (value) => dateOf(value, "America/New_York").toISOString();
  assert.equal(local("2024-03-10T06:59:59Z"), "2024-03-10T01:59:59.000Z");
  assert.equal(local("2024-03-10T07:00:00Z"), "2024-03-10T03:00:00.000Z");
  assert.equal(local("2024-03-10T02:30"), "2024-03-10T02:30:00.000Z");
  assert.equal(local("2024-11-03T01:30-04:00"), local("2024-11-03T01:30-05:00"));
  assert.equal(local(0), "1969-12-31T19:00:00.000Z");
});

test("entered dates must exist even where the date constructor would roll into March", () => {
  const writer = new Intl.DateTimeFormat("en-US", { timeZone: "UTC" });
  assert.equal(dateIn("2/29/1900", writer), undefined);
  assert.deepEqual(dateIn("2/29/2000", writer), at("2000-02-29"));
  assert.deepEqual(dateOf("2/29/1900"), at("1900-03-01"));
  assert.equal(dateOf({ year: 2024, day: 1.5 }), undefined);
  assert.equal(secondsOf({ minutes: Infinity }), undefined);
  assert.equal(isCalendarValue("weekStart", 8), false);
  assert.equal(isCalendarValue("selectedFormat", "yyyy-MM-dd"), false);
  assert.equal(isCalendarValue("lastYear", null), true);
});

test("regional week starts and minimum days can select different years", () => {
  const week = { yearForWeekOfYear: 2021, weekOfYear: 1 };
  assert.deepEqual(weekOf(week, "en-US").selected, at("2020-12-27"));
  assert.deepEqual(weekOf(week, "de-DE").selected, at("2021-01-04"));
  assert.deepEqual(weekOf(week, "de-DE", 0).end, at("2021-01-09"));
});

test("range limits, missing callback answers and closed years include the leap day", () => {
  const shown = at("2024-02-14");
  const values = { shown, selected: at("2024-01-31"), end: at("2024-03-01"), weekStart: 1 };
  assert.deepEqual(daysOf(values), { days: 29, firstWeekday: 3, index: -1, "range-end": 29 });
  assert.deepEqual(daysOf({ ...values, isFilled: true, selected: shown }),
    { days: 29, firstWeekday: 3, index: 13, "range-end": 28 });
  assert.equal(closedDays({ shown, allowed: { days: {} } }), undefined);
  assert.equal(closedDays({ shown, allowed: { years: { 2024: false } } })["closed-29"], 28);
});

test("a limit exactly at the next minute closes the earlier row only", () => {
  const selected = at("2024-02-29T23:59Z");
  const columns = { minute: { rows: 1, digits: 2 } };
  const result = wheelsOf(columns, { first: selected, selected });
  assert.deepEqual(result.slots.minute, ["58", "59", "00"]);
  assert.deepEqual(result.numbers, {
    "minute-row": 1, "minute-closed": 0, "minute-closed-end": 0,
    "minute-closed-2": 2, "minute-closed-2-end": 2,
  });
  const limits = { first: selected, last: at("2024-02-29") };
  assert.equal(yearsOf({ columns: 3, above: 2, least: 18 }, limits), undefined);
});

test("missing selections use supplied words and the nearest month inside the limits", () => {
  const control = { ...picker, variant: "range" };
  const words = { unset: { each: ["From", "To"] } };
  const values = { words, today: "2023-12-31", first: "2024-02-29" };
  const facts = calendarOf(control, values);
  assert.deepEqual(facts.slots, { headline: ["From – To"], month: ["February 2024"] });
  assert.equal(facts.numbers["headline-unset"], 1);
  assert.deepEqual(calendarFacts(control, {}).slots, {});
  assert.equal(calendarFacts(picker, { mode: "missing" }), undefined);
});

test("a full turn backward on a localized wheel shows zero without a minus sign", () => {
  const values = { selected: at("2024-02-29"), words: { wheels: {} }, secondStep: 15 };
  const { slots } = wheelsOf({ second: { rows: 4, digits: 2 } }, values, "en-US");
  assert.deepEqual(slots.second, ["00", "15", "30", "45", "00", "15", "30", "45", "00"]);
});
