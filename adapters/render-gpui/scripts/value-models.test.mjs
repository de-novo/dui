import assert from "node:assert/strict";
import { test } from "node:test";
import { readFileSync } from "node:fs";
import { textPlaces } from "./picture-texts.mjs";
import { compareWords } from "./picture-words.mjs";
import { valueCases, valueModel } from "./value-models.mjs";

const measured = JSON.parse(readFileSync(new URL("../../../rules/controls/measured/uikit-values.v1.json", import.meta.url), "utf8"));
const { cases } = valueCases("uikit", measured);
/// The lines of a picture that are not what its host shows, when dui paints these from top to bottom.
const wrong = (id, ...lines) => compareWords(textPlaces(cases[id], 8), lines.map((text, at) => ({ node: `${at}`, text, x: 20, y: 10 + 8 * at, width: 60, height: 6 }))).wrong.length;

test("the markers of a list are read with its lines", () => {
  assert.equal(wrong("text-list-decimal", "1.\t", "Harbour", "2.\t", "Bridge", "3.\t", "Lantern"), 0);
  assert.equal(wrong("text-list-decimal", "1.\t", "Harbour", "2.\t", "Bridge", "4.\t", "Lantern"), 1, "another marker");
  assert.equal(wrong("text-list-decimal", "1.\t", "Harbour", "2.\t", "Badge", "3.\t", "Lantern"), 1, "another word");
  assert.equal(wrong("text-list-decimal", "Harbour", "Bridge", "Lantern"), 1, "no marker");
  assert.equal(wrong("text-list-roman", "I)\t", "Harbour", "II)\t", "Bridge", "III)\t", "Lantern"), 0);
});

test("a redacted text shows a bar for each letter, and never its word", () => {
  const bars = (count) => "\u{100bb7}".repeat(count);
  assert.deepEqual([bars(7), bars(6), "Harbour"].map((line) => wrong("redacted-line", line)), [0, 1, 1]);
  assert.deepEqual([[bars(11), bars(11)], [bars(11), bars(10)]].map((lines) => wrong("redacted-lines", ...lines)), [0, 1]);
  assert.deepEqual(["Harbour", bars(7)].map((line) => wrong("redacted-private", line)), [1, 0]);
});

test("the visible mark of a space is read, and one that is missing is found", () => {
  assert.equal(wrong("text-marks-invisible", "one\u2423two\t", "three", "four"), 0);
  assert.equal(wrong("text-marks-invisible", "one two\t", "three", "four"), 1);
  assert.equal(wrong("text-marks-invisible", "one\u2423ten\t", "three", "four"), 1);
});

test("the value host passes the runtime through while retaining its default text size", () => {
  const title = (host) => {
    const model = valueModel(host, 8, () => "#ffffff")("text-style-title", cases["text-style-title"], "light", 176, 128);
    const text = model.components[0].root.children[0].children[0].children[0];
    return Object.fromEntries(text.style.map(({ property, value }) => [property, value.value]));
  };
  const runtime = readFileSync(new URL("../../../rules/controls/measured/iphone-values.v1.json", import.meta.url), "utf8");
  const { system } = JSON.parse(runtime);
  const phoneHost = JSON.parse(readFileSync(new URL("../../../rules/controls/measured/uikit-phone.v1.json", import.meta.url), "utf8"));
  assert.equal(phoneHost.system.os, system.os);
  assert.equal(phoneHost.system.catalyst, system.catalyst);
  const mac = title("uikit");
  const phone = title("iphone");
  assert.equal(mac.fontSize, 28);
  assert.equal(mac.fontLeading, 1.0234);
  assert.equal(mac.fontAscentOverride, undefined);
  assert.equal(mac.fontDescentOverride, undefined);
  assert.equal(phone.fontSize, mac.fontSize);
  assert.equal(phone.fontAscentOverride, 1950 / 2048);
  assert.equal(phone.fontDescentOverride, 494 / 2048);
  assert.equal(phone.fontLeading, 0.5859);
});
