import assert from "node:assert/strict";
import test from "node:test";
import { dateOf, calendarFacts } from "./calendar.mts";
const month = { platform: "macos", look: "appkit", kind: "calendar" };
const field = { ...month, kind: "date-picker" };
const at = (text) => dateOf(text);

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
