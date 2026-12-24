import assert from "node:assert/strict";
import { test } from "node:test";
import { minimalDaysOf, periodSpaces } from "./cldr-facts.mjs";

test("the first week of a year needs the days its region asks for", () => {
  assert.deepEqual(["en-US", "de", "ko", "en-GB"].map(minimalDaysOf), [1, 4, 1, 4]);
});

test("AM and PM stand beside a narrow space where the language has one", () => {
  const written = (locale) =>
    periodSpaces(
      new Intl.DateTimeFormat(locale, {
        timeStyle: "short",
        hour12: true,
        timeZone: "UTC",
      }).formatToParts(0),
      locale,
    )
      .map(({ value }) => value)
      .join("");
  assert.equal(written("en-US"), "12:00\u202fAM");
  assert.match(written("tr"), /^\S+\u202f12:00$/);
  assert.match(written("hi"), /^12:00 \S+$/);
});
