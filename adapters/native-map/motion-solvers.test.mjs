// Inputs and outputs captured before the numeric solvers moved to Rust.
import assert from "node:assert/strict";
import test from "node:test";
import { readFileSync } from "node:fs";
import { convertMotion } from "../../scripts/platforms/convert-motion.mjs";
import { framesAlong } from "./motion-along.mjs";
import { decayOf, flingOf } from "./motion-decay.mjs";
import { pathOf } from "./motion-path.mjs";
import { smoothFrames } from "./motion-splines.mjs";
import { creeps, restSeconds, restingAfter, springAt, springOf, settlingSpring } from "./motion-springs.mjs";
import { MotionGap } from "./motion-table.mjs";
import { thinned } from "./motion-thin.mjs";
import { alongPath } from "./motion-ways.mjs";

test("recorded solver endpoints, retained rows, and unsupported inputs", () => {
  const file = new URL("../../crates/dui-native-map/tests/motion_solvers.jsonl", import.meta.url);
  const readers = { framesAlong, decayOf, flingOf, smoothFrames, creeps, restingAfter, restSeconds, springAt, springOf, settlingSpring, thinned, alongPath };
  for (const line of readFileSync(file, "utf8").trim().split("\n")) {
    const [name, args, expected] = JSON.parse(line);
    const read = () => readers[name](...args);
    if (expected.gap) assert.throws(read, { message: expected.gap });
    else assert.equal(JSON.stringify(read()), JSON.stringify(expected.ok), line);
  }
});

test("a spring gap stays on the failed source between two animations", () => {
  const fact = (stiffness, line) => ({
    platform: "Compose", motion: "animate", input: "alpha", values: { from: 0, to: 1 },
    spec: { type: "spring", arguments: { stiffness } },
    from: { syntax: "modifier", text: "α", location: { file: "場所.kt", line, column: 1, start: 0, end: 3 } },
  });
  const bad = fact(-1, 6);
  const result = convertMotion([fact(20, 2), bad, fact(40, 7)], { target: "box" });
  assert.deepEqual(result.animations.map(({ location }) => location.line), [2, 7]);
  assert.deepEqual(result.unresolved, [{ ...bad.from, reason: "The spring has no stiffness or no duration" }]);
});

test("spring trajectories start at the observed state and preserve the critical solution", () => {
  for (const damping of [6, 20, 30]) {
    const spring = { mass: 1, stiffness: 100, damping };
    assert.deepEqual(springAt(spring, -1, 2, 0), { place: -1, speed: 2 });
    if (damping === 20) assert.equal(springAt(spring, -1, 2, 0.5).place, -5 * Math.exp(-5));
  }
  assert.throws(() => restSeconds({ damping: 0 }, { speed: 0, distance: 1 }, 0.1), MotionGap);
});

test("host frames and the supplied fling easing retain identity", () => {
  const a = { offset: 0, value: 1, callback: () => 1 };
  const b = { offset: 1, value: 3 };
  const frames = smoothFrames([a, b]);
  assert.equal(frames[0].callback, a.callback);
  assert.equal(frames[1], b);
  const input = { platform: "Compose", rule: { velocity: "v", friction: "f" }, values: { v: -120, f: 0.015 } };
  const curve = { kind: "linear" };
  assert.equal(flingOf(input, curve).timing.easing, curve);
  const rows = [[0, 2], [0.5, 3], [1, 4]];
  assert.equal(thinned(rows, 0)[1], rows[2]);
});

test("the parser supplies the geometry, including explicit failures", () => {
  const read = (segments) => pathOf("Android", "patternPathMotion", { segments });
  const pattern = read((data) => {
    assert.equal(data, "M0 0L1 0");
    return [{ kind: "move", x: 4, y: 8 }, { kind: "quad", x1: 2, y1: 10, x: 4, y: 12 }];
  });
  assert.deepEqual(pattern.curve.segments[0].slice(-2), [1, 0]);
  assert.throws(() => read(() => "source path unavailable"), /source path unavailable/);
  assert.throws(() => read(() => [{ kind: "move", x: 0, y: 0 }, { kind: "line", x: 0, y: 0 }]), /must not end/);
});

test("nonfinite inputs and unreachable thresholds fail before constructing a trajectory", () => {
  const spring = { mass: 1, stiffness: 100, damping: 20 };
  for (const threshold of [0, -1, NaN, Infinity]) {
    assert.throws(() => restSeconds(spring, { distance: 1, speed: 0 }, threshold), MotionGap);
  }
  assert.throws(() => settlingSpring(0, 1), MotionGap);
  assert.throws(() => settlingSpring(0.5, 1, { rest: -1 }), MotionGap);
  assert.throws(() => springAt(spring, 0, 1, NaN), MotionGap);
  assert.throws(() => framesAlong([{ kind: "move", x: 0, y: 0 }, { kind: "line", x: 1e308, y: Infinity }]), MotionGap);
});

test("a spring without stiffness keeps its diagnostic before looking for a damping ratio", () => {
  const rule = { stiffness: "k", ratio: "ratio" };
  assert.throws(() => springOf("Compose", rule, { k: 0 }, 1), /The spring has no stiffness or no duration/);
  assert.throws(() => springOf("Compose", rule, { k: Infinity }, 1), MotionGap);
});

test("a stationary spring is already at rest and the two decaying modes stay finite", () => {
  const spring = { mass: 1, stiffness: 100, damping: 6 };
  for (const distance of [0, 1e-10, -1e-10]) assert.equal(restingAfter(spring, distance, 0), 0);
  assert.throws(() => restingAfter(spring, NaN, 0), MotionGap);
  assert.throws(() => restingAfter({ ...spring, mass: 0 }, 0, 0), MotionGap);
  const late = springAt({ mass: 0.01, stiffness: 300, damping: 5.715767664977294 }, 3, 7, 5);
  assert.equal(late.place.toPrecision(11), "3.7333651776e-127");
  assert.equal(late.speed.toPrecision(11), "-2.1827875448e-125");
});

test("SwiftUI continues a track after a stationary, tiny or long overdamped spring", () => {
  for (const [to, mass, stiffness, damping, duration] of [[0, 1, 100, 6], [1e-10, 1, 100, 6], [1, 0.01, 300, 5.715767664977294, 5]]) {
    const spring = { type: "Spring", arguments: { mass, stiffness, damping } };
    const keyframes = [
      { type: "SpringKeyframe", arguments: { to, spring, duration } },
      { type: "CubicKeyframe", arguments: { to: 3, duration: 0.5 } },
    ];
    const fact = {
      platform: "iOS", motion: "animate", input: "transform.translation.x",
      spec: { type: "KeyframeTrack", arguments: { initialValue: 0, keyframes } },
      from: { syntax: "call", text: "track", location: { file: "A.swift", line: 1, column: 1, start: 0, end: 5 } },
    };
    const { animations, unresolved } = convertMotion([fact], { target: "card" });
    assert.deepEqual(unresolved, []);
    assert.equal(animations[0].timing.durationMs, duration ? 5500 : 500);
    const frames = animations[0].tracks[0].keyframes;
    assert.equal(frames.at(-1).value.operations[0].translate.x.value, 3);
    assert.ok(frames.every(({ offset, value }, i) => Number.isFinite(value.operations[0].translate.x.value) && offset >= (frames[i - 1]?.offset ?? 0) && offset <= 1));
  }
});
