// The effects of symbols, against what UIKit shows of the whole symbol or of each of its layers:
// scripts/platforms/uikit-motion.mjs records these in fixtures/native-motion/uikit-symbols.json.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertMotion } from "./convert-motion.mjs";
import { symbolDifferences } from "./symbol-looks.mjs";

const read = (path) => JSON.parse(readFileSync(new URL("../../" + path, import.meta.url), "utf8"));
const { gaps } = read("rules/input/motion.v1.json");
const { rows } = read("fixtures/native-motion/uikit-symbols.json");
const from = { syntax: "call", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
const convert = (fact) => convertMotion([{ from, platform: "iOS", motion: "symbol", ...fact }], { target: "symbol" });

test("symbols look as UIKit shows them", () => {
  for (const row of rows) {
    const { animations, unresolved } = convert(row.facts[0]);
    assert.deepEqual(unresolved, [], row.name);
    assert.deepEqual(symbolDifferences(row, animations), [], row.name);
  }
});

const reasonFor = (fact) => {
  const { animations, unresolved } = convert(fact);
  assert.deepEqual(animations, []);
  return unresolved[0].reason;
};

test("what only the symbol or the application knows is a gap", () => {
  assert.equal(reasonFor({ effect: "wiggle" }), `${gaps.symbolWay}: wiggle`);
  assert.equal(reasonFor({ effect: "variableColor" }), `${gaps.symbolLayers}: variableColor`);
  assert.equal(reasonFor({ effect: "variableColor.iterative", layers: ["a", "b"] }), gaps.symbolCount);
  assert.equal(reasonFor({ effect: "rotate.byLayer", layers: ["a", "b"] }), `${gaps.symbolGroups}: rotate`);
  assert.equal(reasonFor({ effect: "drawOn" }), `${gaps.symbolDraw}: drawOn`);
  assert.equal(reasonFor({ effect: "replace.magic" }), `${gaps.symbolMagic}: magic`);
});

test("a symbol comes and goes with the automatic effect", () => {
  for (const [phase, effect] of [["enter", "appear"], ["exit", "disappear"]]) {
    const { animations } = convert({ effect: "automatic", phase });
    assert.deepEqual(animations[0].trigger, { kind: "presence", phase });
    assert.deepEqual(animations[0].tracks, convert({ effect }).animations[0].tracks);
  }
});

test("a symbol whose effect ends runs its round to the end", () => {
  assert.deepEqual(convert({ effect: "pulse", removed: true }), { animations: [], parts: [], unresolved: [] });
});
