// The usual localizations of a Flutter app, `Default…Localizations`, have the English words of
// the table (flutter-words.mjs checks that against the SDK). Each stands where a word of the
// app's own localizations would.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { changeRules } from "../../adapters/native-map/content.mts";
import { speakerAt } from "../../adapters/native-map/words.mts";
import { controlScreen, controlTree } from "../../adapters/native-map/controls.mjs";
import { convertElement } from "./convert.mjs";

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

// Exercise the full tree, including calendar digits, slots and language provenance.
const widget = (type, args = {}, more = {}) => ({ type, arguments: args, ...more });
const inApp = (args, child) => widget("material.MaterialApp", { ...args, home: child });

/** The screen of a widget: what it says beside the tree, and the texts in the slots of its first control. */
function shown(root) {
  const { node, language } = controlScreen({ platform: "flutter", location, ...root }, () => ({ style: [], unresolvedStyle: [] }));
  const all = (one) => [one, ...(one.children ?? []).flatMap(all)];
  const control = all(node).find((one) => one.control);
  const written = (id) => all(control).find((one) => one.id === id).parts.map(({ value }) => value).join("");
  return { language, slots: Object.fromEntries(Object.entries(control.control.slots ?? {}).map(([slot, ids]) => [slot, ids.map(written)])), open: all(node).flatMap((one) => one.unresolvedStyle ?? []) };
}
const picker = widget("material.DatePickerDialog", { initialDate: "2025-01-10", firstDate: "2025-01-06", lastDate: "2025-01-25" });

test("a dialog writes its words and dates in the language that the app names", () => {
  const { slots, language, open } = shown(inApp({ locale: "de", supportedLocales: ["en", "de"], localizationsDelegates: ["GlobalMaterialLocalizations.delegate"] }, picker));
  assert.deepEqual([slots.title, slots.cancel, slots.headline, slots.month], [["Datum auswählen"], ["Abbrechen"], ["Fr., 10. Jan."], ["Januar 2025"]]);
  assert.deepEqual(slots.weekdays, ["M", "D", "M", "D", "F", "S", "S"]);
  assert.deepEqual(language, { language: "de", source: "state" });
  assert.deepEqual(open, []);
});

test("without a language the platform's own words stay, and the screen says that they are the usual ones", () => {
  const { slots, language } = shown(picker);
  assert.equal(slots.title, undefined);
  assert.deepEqual(slots.headline, ["Fri, Jan 10"]);
  assert.deepEqual(language, { language: "en", source: "default" });
});

test("the app's own words come before those of the language", () => {
  const words = widget("material.MaterialLocalizations", { okButtonLabel: "Done" });
  const { slots } = shown(widget("widgets.Localizations", { locale: "de", delegates: [words], child: picker }));
  assert.deepEqual([slots.confirm, slots.cancel], [["Done"], ["Abbrechen"]]);
});

test("an app shows the nearest language that it supports, or else its first one", () => {
  const titleIn = (locale, supportedLocales) => shown(inApp({ locale, supportedLocales, localizationsDelegates: ["GlobalMaterialLocalizations.delegate"] }, picker)).slots.title;
  assert.deepEqual(titleIn("de_AT", ["en", "de"]), ["Datum auswählen"]);
  assert.deepEqual(titleIn("ko", ["de", "en"]), ["Datum auswählen"]);
  assert.deepEqual(titleIn("fr_CA", ["fr", "fr_CA"]), ["Sélectionner la date"]);
});

test("a language of the package writes a date without a leading zero, and the usual one with it", () => {
  const input = widget("material.DatePickerDialog", { ...picker.arguments, initialEntryMode: "DatePickerEntryMode.input" });
  const textIn = (args) => shown(widget("widgets.Localizations", { ...args, child: input })).slots.text;
  assert.deepEqual(textIn({ locale: "de" }), ["10.1.2025"]);
  assert.deepEqual(textIn({ locale: "en" }), ["01/10/2025"]);
  assert.deepEqual(textIn({ locale: "en", delegates: ["GlobalMaterialLocalizations.delegate"] }), ["1/10/2025"]);
});

test("a language without dates of its own writes those of English", () => {
  const { slots } = shown(widget("widgets.Localizations", { locale: "ug", child: picker }));
  assert.deepEqual([slots.month, slots.weekdays], [["January 2025"], ["S", "M", "T", "W", "T", "F", "S"]]);
  assert.notDeepEqual(slots.cancel, ["Cancel"]);
});

// The words that the looks have themselves are those of `DefaultMaterialLocalizations`,
// `DefaultCupertinoLocalizations` and `DefaultWidgetsLocalizations`, which the table has as English.
test("each look writes the English word of the label that its slot has", () => {
  const rules = changeRules("flutter").words;
  const { say } = speakerAt({}, {}, rules);
  const tables = Object.fromEntries(["flutter", "material3", "cupertino"].map((name) => [name, JSON.parse(readFileSync(new URL(`../../rules/controls/${name}.v1.json`, import.meta.url), "utf8")).controls]));
  const textsOf = (part) => (Array.isArray(part) ? part.flatMap(textsOf) : part && typeof part === "object" ? [...(typeof part.text === "string" ? [part.text] : []), ...Object.values(part.use?.texts ?? {}), ...Object.values(part).flatMap(textsOf)] : []);
  const wrong = [];
  for (const [name, slots] of Object.entries(rules.slots)) {
    const [look, kind] = name.split(/[/:]/);
    const texts = textsOf(tables[look][kind] ?? tables.material3[kind]);
    for (const [slot, label] of Object.entries(slots)) if (label && !texts.includes(say(label))) wrong.push(`${name} ${slot}: ${say(label)}`);
  }
  assert.deepEqual(wrong, []);
});

const only = (slots, start) => Object.fromEntries(Object.entries(slots).filter(([slot]) => slot.startsWith(start)));

test("the days of a calendar have the digits of the language", () => {
  const daysIn = (locale) => only(shown(widget("widgets.Localizations", { locale, child: picker })).slots, "day-");
  const persian = daysIn("fa");
  assert.equal(Object.keys(persian).length, 31);
  assert.deepEqual([persian["day-1"], persian["day-20"], persian["day-31"]], [["۱"], ["۲۰"], ["۳۱"]]);
  assert.deepEqual(daysIn("ne_NP")["day-12"], ["१२"]);
  assert.deepEqual(daysIn("de"), {});
});

test("the numbers of Arabic are Latin outside Egypt, and those of its dates are not", () => {
  const slotsIn = (locale) => shown(widget("widgets.Localizations", { locale, child: picker })).slots;
  assert.deepEqual(only(slotsIn("ar"), "day-"), {});
  assert.deepEqual(slotsIn("ar_EG")["day-10"], ["١٠"]);
  assert.match(slotsIn("ar").month[0], /٢٠٢٥/);
});

test("a clock has the digits of the language in its time and around its dial", () => {
  const time = widget("material.TimePickerDialog", { initialTime: { type: "material.TimeOfDay", arguments: { hour: 19, minute: 5 } } });
  const slotsIn = (locale) => shown(widget("widgets.Localizations", { locale, child: time })).slots;
  const long = slotsIn("fa");
  assert.deepEqual([long.hour, long.minute, long["dial-00"], long["dial-23"]], [["۱۹"], ["۰۵"], ["۰۰"], ["۲۳"]]);
  const short = slotsIn("mr");
  assert.deepEqual([short.hour, short.minute, short["dial-12"], short["dial-13"]], [["७"], ["०५"], ["१२"], undefined]);
  assert.deepEqual(only(slotsIn("de"), "dial-"), {});
});

test("a list of years writes each year as the language does", () => {
  const years = widget("material.YearPicker", { firstDate: "2020-01-01", lastDate: "2034-12-31", selectedDate: "2025-01-10" });
  const firstIn = (locale) => shown(widget("widgets.Localizations", { locale, child: years })).slots.years?.[1];
  assert.deepEqual(["en", "ko", "hr", "ar"].map(firstIn), ["2020", "2020년", "2020.", "٢٠٢٠"]);
});

test("the look has a place for each number that a language writes", () => {
  const { controls } = JSON.parse(readFileSync(new URL("../../rules/controls/flutter.v1.json", import.meta.url), "utf8"));
  const every = (part) => [part, ...(part.parts ?? []).flatMap(every)];
  const inside = every(controls["date-picker"].root).find(({ use }) => use?.kind === "calendar").use.slots;
  assert.deepEqual(Object.keys(inside).filter((slot) => slot.startsWith("day-")), Array.from({ length: 31 }, (_, at) => `day-${at + 1}`));
  assert(Object.entries(inside).every(([slot, outer]) => slot === outer));
  const dial = every(controls["time-picker"].root).filter(({ slot }) => slot?.startsWith("dial-"));
  assert(dial.every(({ slot, text }) => slot === `dial-${text}`));
  assert.deepEqual(new Set(dial.map(({ text }) => text)).size, 24);
});
