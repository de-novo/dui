// Animators that the application holds, turns around or lets go on, and transitions that a finger
// drives, against what UIKit shows: scripts/platforms/uikit-motion.mjs records these in
// fixtures/native-motion/uikit-running.json.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertMotion } from "./convert-motion.mjs";
import { progressAt } from "./play-motion.mjs";

const { rows } = JSON.parse(readFileSync(new URL("../../fixtures/native-motion/uikit-running.json", import.meta.url), "utf8"));
const from = { syntax: "call", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
const convert = (spec) => convertMotion([{ from, platform: "iOS", motion: "change", inputs: ["UIView.alpha"], spec }], { target: "card" });

/** UIKit starts what goes on up to this many milliseconds after the call. */
const LATE = 25;

test("what goes on is where UIKit has it", () => {
  for (const { name, facts, at } of rows) {
    const { animations, unresolved } = convert(facts[0].spec);
    assert.deepEqual(unresolved, [], name);
    const off = (late) => Math.max(...at.map(([time, share]) => Math.abs(progressAt(animations[0], time - late) - share)));
    const best = Math.min(...Array.from({ length: LATE * 4 + 1 }, (_, step) => off(step / 4)));
    assert.ok(best < 0.001, `${name}: ${best}`);
  }
});

test("an animator that the application ends shows the place it names", () => {
  const animator = (finalPosition) => ({ type: "UIViewPropertyAnimator", arguments: { duration: 1, curve: "linear", fractionComplete: 0.3, finalPosition } });
  const ends = (position) => convert(animator(position)).animations[0];
  assert.deepEqual([progressAt(ends("end"), 0), progressAt(ends("start"), 0)], [1, 0]);
  assert.ok(Math.abs(progressAt(ends("current"), 400) - 0.3) < 1e-9);
});
