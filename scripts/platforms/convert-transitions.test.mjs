// Transitions, screens and table rows against what UIKit draws of them on the way:
// scripts/platforms/uikit-motion.mjs records them in fixtures/native-motion.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertMotion } from "./convert-motion.mjs";
import { shownAt } from "./play-motion.mjs";

const read = (path) => JSON.parse(readFileSync(new URL("../../" + path, import.meta.url), "utf8"));
const from = { syntax: "call", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
const convert = (facts) => convertMotion(facts.map((fact) => ({ from, platform: "iOS", motion: "transition", ...fact })), { target: "card" });
/** Pixels of the pictures have 256 steps, and a corner is found to a part of a point. */
const STEP = 0.012;

function same({ name, phase, facts, at, tolerance }) {
  const { animations, unresolved } = convert(facts);
  assert.deepEqual(unresolved, [], name);
  const ofPhase = animations.filter(({ trigger }) => trigger?.phase === phase);
  for (const [time, { corners, opacity, shade, blur = 0 }] of at) {
    const shown = shownAt(ofPhase, time, facts[0].size);
    assert.ok(Math.abs(shown.opacity - opacity) < STEP, `${name} at ${time}: opacity ${shown.opacity}, not ${opacity}`);
    if (!corners) continue;
    assert.ok(Math.abs(shown.shade - shade) < STEP, `${name} at ${time}: shade ${shown.shade}, not ${shade}`);
    assert.ok(Math.abs(shown.blur - blur) < 0.01, `${name} at ${time}: blur ${shown.blur}, not ${blur}`);
    const off = Math.max(...corners.flat().map((value, index) => Math.abs(value - shown.corners.flat()[index])));
    assert.ok(off <= tolerance, `${name} at ${time}: ${JSON.stringify(shown.corners)}, not ${JSON.stringify(corners)}`);
  }
}

for (const file of ["uikit-transitions", "uikit-screens", "swiftui-contents", "swiftui-scrolls"]) {
  test(`${file} look as the platform draws them`, () => {
    for (const row of read(`fixtures/native-motion/${file}.json`).rows) same(row);
  });
}
