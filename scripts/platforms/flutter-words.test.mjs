import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { differingDefaults, sparse, TABLE, wordsIn } from "./flutter-words.mjs";

const DATES = `
  'en': intl.DateSymbols(
    NAME: 'en',
    MONTHS: const <String>['January', 'May'],
    STANDALONEMONTHS: const <String>['January', 'May'],
    NARROWWEEKDAYS: const <String>['S', 'M'],
  ),
  'ko': intl.DateSymbols(
    NAME: 'ko',
    ZERODIGIT: '0',
    MONTHS: const <String>['1월', '5월'],
    STANDALONEMONTHS: const <String>['일월', '오월'],
    NARROWWEEKDAYS: const <String>['일', '월'],
  ),
`;
const files = (words) => [...Object.entries(words).map(([name, labels]) => [name, JSON.stringify(labels)]), ["generated_date_localizations.dart", DATES]];

test("what only a screen reader says is no word of a picture", () => {
  const { en } = wordsIn(files({ "material_en.arb": { okButtonLabel: "OK", "@okButtonLabel": {}, dialogLabel: "Dialog", expandedHint: "Expanded" } }));
  assert.deepEqual(en.material, { okButtonLabel: "OK" });
});

test("a language keeps the words that differ from English, and all forms of a count", () => {
  const all = wordsIn(files({
    "material_en.arb": { okButtonLabel: "OK", cancelButtonLabel: "Cancel" },
    "material_ko.arb": { okButtonLabel: "OK", cancelButtonLabel: "취소" },
    "cupertino_en.arb": { timerPickerHourLabelOther: "hours" },
    "cupertino_ko.arb": { timerPickerHourLabelOther: "hours" },
  }));
  const { ko } = sparse(all);
  assert.deepEqual([ko.material, ko.cupertino], [{ cancelButtonLabel: "취소" }, { timerPickerHourLabelOther: "hours" }]);
  assert.deepEqual([ko.dates.weekdays, ko.dates.months, ko.dates.monthsAlone], [["일", "월"], ["1월", "5월"], ["일월", "오월"]]);
});

test("the table names its source, and the languages of it have the letters of a week", () => {
  const { source, languages } = JSON.parse(readFileSync(TABLE, "utf8"));
  assert.equal(source.license, "BSD-3-Clause");
  assert.match(source.url, /github\.com\/flutter\/flutter\/tree\/[0-9a-f]{40}\//);
  const without = Object.entries(languages).filter(([name, { dates }]) => !name.includes("_") && dates?.weekdays.length !== 7);
  // The package has no dates of Tibetan and Uyghur, and writes the English ones.
  assert.deepEqual(without.map(([name]) => name), ["bo", "ug"]);
  assert.equal(languages.ko.material.cancelButtonLabel, "취소");
});

test("the usual localizations have the English words of the table", () => {
  const text = "class DefaultMaterialLocalizations implements MaterialLocalizations {\n  String get okButtonLabel => 'OK';\n  String get cancelButtonLabel =>\n      'Cancel';\n  String get dialogLabel => 'Dialog';\n}\n";
  assert.deepEqual(differingDefaults("material", text, { okButtonLabel: "OK", cancelButtonLabel: "CANCEL" }), ["material.cancelButtonLabel"]);
  assert.throws(() => differingDefaults("material", "", {}), /No words/);
});
