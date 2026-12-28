import assert from "node:assert/strict";
import test from "node:test";
import { dateOf, calendarFacts } from "./calendar-values.mjs";
import { daysAround, daysOf, decorationsOf, following, weekOf, weekStartOf, weekdayNames } from "./calendar-interop.mts";

const month = { platform: "macos", look: "appkit", kind: "calendar" };
const field = { ...month, kind: "date-picker" };
const at = (text) => dateOf(text);

test("six weeks hold the days of the months around", () => {
  const shown = at("2026-01-02");
  const { before, after } = daysAround(shown, daysOf({ shown }), { weeks: 6 });
  assert.deepEqual(before, ["28", "29", "30", "31"]);
  assert.deepEqual(after, ["1", "2", "3", "4", "5", "6", "7"]);
  const february = at("2026-02-10");
  assert.equal(daysAround(february, daysOf({ shown: february }), { weeks: 6 }).before, undefined);
  // GTK puts a week of January before it.
  const led = daysAround(february, daysOf({ shown: february }), { weeks: 6, leads: true });
  assert.deepEqual([led.before[0], led.before.length, led.after.length], ["25", 7, 7]);
});

test("a language names the weekdays and its region begins the week", () => {
  assert.deepEqual(weekdayNames(0, "en-US", { letters: { en: 2 } }).slice(0, 2), ["Su", "Mo"]);
  assert.deepEqual(weekdayNames(1, "de-DE", { letters: { en: 2 } }).slice(0, 3), ["M", "D", "M"]);
  assert.deepEqual([weekStartOf("en-US"), weekStartOf("de-DE")], [0, 1]);
});

test("a range lasts as long as the application says, up to the end of the month on show", () => {
  const end = (selected, days) => calendarFacts(month, { selected: at(selected), choice: "range", interval: days * 86400, mode: "yearMonthDay" }).numbers["range-end"];
  assert.equal(end("2026-01-02", 3), 4);
  assert.equal(end("2026-01-29", 6), 30);
  const single = calendarFacts(month, { selected: at("2026-01-02"), interval: 86400, mode: "yearMonthDay" });
  assert.equal(single.numbers["range-end"], undefined);
});

test("each part of a date is a control of its own, with the marks of the language between them", () => {
  const parts = (mode, locale) => calendarFacts({ ...field, locale }, { selected: at("2026-01-02T09:41:00"), mode }).slots.text;
  const text = (...given) => parts(...given).map(({ slots }) => slots.content[0]).join("|");
  const names = (...given) => parts(...given).map(({ control }) => control.variant).join(" ");
  assert.equal(text(["yearMonthDay"], "en-US"), "1|/|2|/|2026");
  assert.equal(names(["yearMonthDay"], "en-US"), "month mark day mark year");
  assert.equal(text(["yearMonthDay", "hourMinute"], "en-US"), "1|/|2|/|2026|, |9|:|41|\u202f|AM");
  assert.equal(names(["hourMinute"], "en-US"), "hour time-mark minute mark period");
  assert.equal(text(["yearMonthDay", "hourMinute"], "de-DE"), "2|.|1|.|2026|, |09|:|41");
  assert.equal(names(["hourMinute"], "de-DE"), "hour-24 time-mark minute");
  assert.equal(parts(["yearMonthDay"], "en-US").every(({ control }) => control.kind === "date-field"), true);
  assert.equal(calendarFacts(field, { selected: at("2026-01-02"), mode: ["era"] }), undefined);
});

test("the month after the one on show has a grid of its own, and the rest of a range", () => {
  const utc = (...date) => new Date(Date.UTC(...date));
  const { shown, numbers } = following({ shown: utc(2024, 11, 1), selected: utc(2024, 11, 30), end: utc(2025, 0, 2) });
  assert.deepEqual(shown, utc(2025, 0, 1));
  assert.deepEqual(numbers, { "next-days": 31, "next-firstWeekday": 3, "next-index": -1, "next-range-end": 1 });
  assert.equal(following({ shown: utc(2025, 0, 1), selected: utc(2025, 0, 10), end: utc(2025, 0, 16) }).numbers["next-index"], undefined);
});

test("a week of the year begins as its region counts", () => {
  const days = (weekOfYear, yearForWeekOfYear, locale) => Object.values(weekOf({ weekOfYear, yearForWeekOfYear }, locale)).map((date) => date.toISOString().slice(0, 10));
  assert.deepEqual(days(1, 2026, "en-US"), ["2025-12-28", "2026-01-03"]);
  assert.deepEqual(days(1, 2026, "de-DE"), ["2025-12-29", "2026-01-04"]);
  // The first of January 2027 is a Friday, so Germany counts its week to the year before.
  assert.deepEqual(days(1, 2027, "de-DE"), ["2027-01-04", "2027-01-10"]);
});

test("a decoration goes to its day of the month on show", () => {
  const decorations = [{ date: at("2026-01-09"), decoration: "a" }, { date: at("2026-02-09"), decoration: "b" }];
  assert.deepEqual(decorationsOf(at("2026-01-02"), decorations), { "decoration-9": ["a"] });
});
