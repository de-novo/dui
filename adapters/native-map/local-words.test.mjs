import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { changeRules } from "./content-rules.mjs";
import { controlScreen } from "./controls.mjs";
import { speakerAt } from "./local-words.mjs";

const location = { file: "main.dart", line: 1, column: 1 };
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
