// Views of UIKit that move by themselves, against what UIKit shows of them:
// scripts/platforms/uikit-motion.mjs records these in fixtures/native-motion/uikit-widgets.json.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertMotion } from "./convert-motion.mjs";
import { valueAt } from "./play-motion.mjs";

const read = (path) => JSON.parse(readFileSync(new URL("../../" + path, import.meta.url), "utf8"));
const { gaps } = read("rules/input/motion.v1.json");
const { rows } = read("fixtures/native-motion/uikit-widgets.json");
const from = { syntax: "call", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
const convert = (facts) => convertMotion(facts.map((fact) => ({ from, platform: "iOS", ...fact })), { target: "card" });
const factOf = (name) => rows.find((row) => row.name === name).facts[0];

test("the views have the values that UIKit shows", () => {
  for (const { name, facts, at } of rows) {
    const { animations, unresolved } = convert(facts);
    assert.deepEqual(unresolved, [], name);
    for (const [time, { opacity, width, picture }] of at) {
      const value = valueAt(animations[0], time);
      if (opacity !== undefined) assert.ok(Math.abs(value.alpha - opacity) < 0.005, `${name} at ${time}: ${value.alpha}, not ${opacity}`);
      if (width !== undefined) assert.ok(Math.abs(value.length - width) < 0.01, `${name} at ${time}: ${value.length}, not ${width}`);
      if (picture !== undefined) assert.deepEqual(value.start, facts[0].pictures[picture], `${name} at ${time}`);
    }
  }
});

test("a progress that the application sets stands still", () => {
  const [{ timing }] = convert([{ motion: "widget", type: "UIPageControlProgress", arguments: { currentProgress: 0.25 } }]).animations;
  assert.deepEqual([timing.paused, timing.delayMs / timing.durationMs], [true, -0.25]);
});

test("a sequence over a picture of the element is a gap", () => {
  const { animations, unresolved } = convert([{ ...factOf("three pictures"), hasPicture: true }]);
  assert.deepEqual([animations, unresolved[0].reason], [[], gaps.ownPicture]);
});
