// Where SwiftUI scrolls its content, and what moves beside the caret of a drop:
// scripts/platforms/uikit-motion.mjs records these in fixtures/native-motion.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertMotion } from "./convert-motion.mjs";
import { progressAt } from "./play-motion.mjs";

const read = (name) => JSON.parse(readFileSync(new URL(`../../fixtures/native-motion/${name}.json`, import.meta.url), "utf8")).rows;
const from = { syntax: "call", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
const convert = (fact) => convertMotion([{ from, platform: "iOS", ...fact }], { target: "card" });

test("content goes where SwiftUI scrolls it", () => {
  for (const { name, facts: [fact], at: [[, place]] } of read("swiftui-scroll-places")) {
    const [{ timing, tracks: [{ keyframes }] }] = convert(fact).animations;
    assert.equal(timing.durationMs, 0, name);
    assert.equal(keyframes.at(-1).value.operations[0].translate.y.value, fact.offset - place, name);
  }
  const [fact] = read("swiftui-scroll-places")[0].facts;
  assert.equal(convert({ ...fact, spec: { type: "linear", arguments: { duration: 0.4 } } }).animations[0].timing.durationMs, 400);
  const { offset: _offset, ...unknown } = fact;
  assert.match(convert(unknown).unresolved[0].reason, /The place and size of what scrolls are not known/);
});

test("a view moves beside the caret of a drop on its spring", () => {
  const [animation] = convert({ motion: "change", box: "position", spec: { type: "UITextCursorDropPositionAnimator.animate", arguments: {} } }).animations;
  for (const { name, animated, at } of read("uikit-carets")) {
    if (!animated) {
      assert.ok(at.every(([, share]) => share === 1), name);
      continue;
    }
    const off = (late) => Math.max(...at.map(([time, share]) => Math.abs(progressAt(animation, Math.max(time - late, 0)) - share)));
    const best = Math.min(...Array.from({ length: 101 }, (_, step) => off(step / 4)));
    // The frame in which it starts still shows the place before, so one sample is up to 0.0013 off.
    assert.ok(best < 0.0015, `${name}: ${best}`);
  }
});
