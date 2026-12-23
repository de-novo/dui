// Animations that start while another one moves the same property, against what UIKit shows:
// scripts/platforms/uikit-motion.mjs records these in fixtures/native-motion/uikit-interrupted.json.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertMotion } from "./convert-motion.mjs";
import { between } from "./play-motion.mjs";

const { rows } = JSON.parse(readFileSync(new URL("../../fixtures/native-motion/uikit-interrupted.json", import.meta.url), "utf8"));
const from = { syntax: "call", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
const numberIn = (value) => (value.kind === "number" ? value.value : value.operations[0].translate.x.value);

/** What the one animation gives its property at `time`, and whether that adds to another. */
function valueAt({ timing, tracks: [track] }, time) {
  const [start, end, share] = between(track, timing, time);
  const [first, last] = [start, end].map(({ value }) => numberIn(value));
  return first + (last - first) * share;
}

test("an animation takes over where UIKit lets it", () => {
  for (const { name, platform, before, facts, at } of rows.filter(({ facts: [fact] }) => fact.removedAfter === undefined)) {
    const [{ input, values, spec }] = facts;
    const { animations, unresolved } = convertMotion([{ from, platform, ...facts[0] }], { target: "card" });
    assert.deepEqual(unresolved, [], name);
    const isPlace = input === "UIView.center.x";
    const adds = isPlace && spec.type !== "UIView.animateKeyframes";
    for (const [time, shown] of at) {
      // The first animation goes on beside a second one that adds up.
      const under = adds ? values.to + (before - values.from) * Math.max(0.6 - time / 1000, 0) : isPlace ? values.to : 0;
      const value = valueAt(animations[0], time) + under;
      assert.ok(Math.abs(value - shown) < 0.002, `${name}, ${time} ms: ${value}, not ${shown}`);
    }
  }
});

/** The value while the animation shows, on its way there or back. */
function repeatedAt({ timing, tracks }, time) {
  const run = time / timing.durationMs;
  if (run >= (timing.iterations ?? 1)) return undefined;
  const isBack = timing.direction === "alternate" && Math.floor(run) % 2 === 1;
  const passed = (run % 1) * timing.durationMs;
  return valueAt({ timing, tracks }, isBack ? timing.durationMs - passed : passed);
}

test("a layer has its own value again when its animation is removed", () => {
  for (const { name, platform, before, facts, at } of rows.filter(({ facts: [fact] }) => fact.removedAfter !== undefined)) {
    const { animations, unresolved } = convertMotion([{ from, platform, ...facts[0] }], { target: "card" });
    assert.deepEqual(unresolved, [], name);
    for (const [time, shown] of at) {
      const value = animations.length ? (repeatedAt(animations[0], time) ?? before) : before;
      assert.ok(Math.abs(value - shown) < 0.002, `${name}, ${time} ms: ${value}, not ${shown}`);
    }
  }
});

test("a value of the running application comes with the fact", () => {
  const duration = { reads: "UIViewControllerAnimatedTransitioning.transitionDuration" };
  const fact = { from, platform: "iOS", motion: "animate", trigger: { kind: "presence", phase: "enter" }, input: "UIView.alpha", values: { from: 0, to: 1 }, spec: { type: "UIView.animate", arguments: { withDuration: duration } } };
  const { animations: [animation] } = convertMotion([{ ...fact, given: { [duration.reads]: 0.45 } }], { target: "card" });
  assert.equal(animation.timing.durationMs, 450);
  const { animations, unresolved: [unknown] } = convertMotion([fact], { target: "card" });
  assert.deepEqual([animations, unknown.reason], [[], `Only the running application has the value: ${duration.reads}`]);
});
