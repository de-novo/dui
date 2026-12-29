// The usual localizations of a Flutter app, `Default…Localizations`, have the English words of
// the table (flutter-words.mjs checks that against the SDK). Each stands where a word of the
// app's own localizations would.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { controlTree } from "../../adapters/native-map/controls.mts";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";

const read = (path) => JSON.parse(readFileSync(new URL(`../../${path}`, import.meta.url), "utf8"));
const { cases } = read("fixtures/native-content/flutter-words.json");
const { en } = read("rules/input/flutter-words.v1.json").languages;
const location = { file: "main.dart", line: 1, column: 1, start: 0, end: 1 };
const drawn = (widget, environment) => JSON.stringify(controlTree({ platform: "flutter", ...structuredClone(widget), environment, location }, convertElement));

// What the table has in another form than one word.
const OTHERS = {
  narrowWeekdays: en.dates.weekdays,
  firstDayOfWeekIndex: 0,
  timerPickerHourLabels: ["hour", "hours"],
  timerPickerMinuteLabels: ["min."],
  timerPickerSecondLabels: ["sec."],
};

/** Each label that a case proves, with the object of localizations that has it. */
const labels = cases.flatMap(({ widget, environment, proves }) =>
  Object.entries(proves).flatMap(([path, inputs]) => {
    const [, at, label] = /^arguments\/delegates\/(\d+)\/arguments\/(\w+)$/.exec(path) ?? [];
    const holder = widget.arguments.delegates?.[at];
    return label && inputs.length ? [{ widget, environment, at, label, library: holder.type.split(".")[0] }] : [];
  }),
);

/** The widget with the object of localizations changed. */
function changed({ widget, at }, change) {
  const other = structuredClone(widget);
  change(other.arguments.delegates[at]);
  return other;
}

test("a class of the app that builds on the usual localizations gives its words as any other", () => {
  for (const one of labels) {
    const other = changed(one, (words) => (words.type = words.type.replace(".", ".Default")));
    assert.equal(drawn(other, one.environment), drawn(one.widget, one.environment), one.label);
  }
});

test("the usual English word stands where the word of the app would", () => {
  const places = new Set();
  for (const one of labels) {
    const { label, library, environment } = one;
    const usual = OTHERS[label] ?? en[library][label];
    assert.notEqual(usual, undefined, label);
    const without = drawn(changed(one, (words) => delete words.arguments[label]), environment);
    assert.equal(drawn(changed(one, (words) => (words.arguments[label] = usual)), environment), without, label);
    assert.notEqual(drawn(one.widget, environment), without, label);
    // The order of the wheels is no word. The toolbar over a selection writes "Delete" in capital letters.
    if (typeof usual === "string" && !label.endsWith("Order")) assert.ok(without.toUpperCase().includes(JSON.stringify(usual).slice(1, -1).toUpperCase()), label);
    places.add(`${library}.${label}`);
  }
  assert.equal(places.size, 120);
});
