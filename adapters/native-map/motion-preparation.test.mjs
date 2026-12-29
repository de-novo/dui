import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertMotion } from "../../scripts/platforms/convert-motion.mjs";
import { throughContainer, toContainerEdge } from "./motion-geometry.mts";
import { added, grouped, piledUp } from "./motion-layers.mts";
import { pointOf } from "./motion-solvers.mts";
import { MotionGap } from "./motion-table.mts";
import { partTrack, partValue } from "./motion-tracks.mts";
import { rotateTracks, scaleTracks } from "./motion-transitions.mts";
import { colorOf } from "./motion-assembly.mts";

test("preparation preserves recorded transform, transition, repeat and color results", () => {
  const file = new URL("../../crates/dui-native-map/tests/motion_preparation.jsonl", import.meta.url);
  const readers = { partTrack, partValue, throughContainer, toContainerEdge, pointOf, added, grouped, piledUp, scaleTracks, rotateTracks, colorOf };
  for (const line of readFileSync(file, "utf8").trim().split("\n")) {
    const [name, args, expected] = JSON.parse(line);
    const read = () => readers[name](...args);
    if (expected.gap) assert.throws(read, { message: expected.gap });
    else assert.equal(JSON.stringify(read()), JSON.stringify(expected.ok), line);
  }
});

test("transform tracks retain easings and keep a missing value different from zero", () => {
  const easing = { kind: "linear", callback: () => "色" };
  easing.self = easing;
  const { keyframes } = partTrack("Compose", { part: "scale" }, [{ offset: 0, easing }, { offset: 0.2, value: 0 }, { offset: 1, previous: true }]);
  assert.equal(keyframes[0].easing, easing);
  assert.equal(Object.hasOwn(keyframes[0], "value"), false);
  assert.deepEqual(keyframes[2].value.operations[0], { scale: { x: 0, y: 0 } });
  const point = [0.25, 0.8];
  assert.equal(pointOf(point, true), point);
  const color = [255, 0, 25, 40];
  assert.equal(colorOf(color), color);
});

test("a repeated group reuses frame values and keeps a held final value", () => {
  const value = { text: "門", read: () => 1 };
  const group = { durationMs: 400 };
  const result = grouped({ timing: { durationMs: 100, iterations: 2, fill: "forwards" }, frames: [{ offset: 0 }, { offset: 1, value }] }, group);
  assert.equal(result.timing, group);
  assert.equal(result.frames.at(-1).value, value);
  assert.deepEqual(result.frames.map((frame) => frame.offset), [0, 0.25, 0.25, 0.5, 0.5, 1]);
});

test("one invalid transform between valid animations stays on its own source", () => {
  const make = (to, line) => ({
    platform: "Android", motion: "animate", input: "translationX", unit: "px", values: { from: 0, to },
    spec: { type: "objectAnimator", arguments: { duration: 200 } },
    from: { syntax: "call", text: "α", location: { file: "動き.kt", line, column: 1, start: 1, end: 3 } },
  });
  const bad = make("missing", 4);
  const { animations, unresolved } = convertMotion([make(0, 3), bad, make(1, 5)], { target: "card" });
  assert.deepEqual(animations.map(({ id, location }) => [id, location.line]), [["card/motion-1", 3], ["card/motion-2", 5]]);
  assert.deepEqual(unresolved, [{ ...bad.from, reason: "A motion value is not known: distance" }]);
  assert.throws(() => partValue("Android", { part: "rotate" }, {}), MotionGap);
});

test("bad repeat clocks and overflowing values fail before expanding the group", () => {
  const frames = [{ offset: 0, value: 0 }, { offset: 1, value: 3 }];
  const timing = { durationMs: 1, iterations: 1e12 };
  assert.throws(() => piledUp({ timing, frames }), /too many samples/);
  assert.throws(() => grouped({ timing, frames }, { durationMs: 1e12 }), /too many samples/);
  assert.throws(() => partValue("Android", { part: "rotate", turns: true }, Number.MAX_VALUE), MotionGap);
  assert.throws(() => partValue("Android", { part: "translate" }, { fraction: Infinity }), MotionGap);
});
