// Exercise the real SDK argument binders and the numeric solver together.
import assert from "node:assert/strict";
import test from "node:test";
import { readFileSync } from "node:fs";
import { convertMotion } from "../../scripts/platforms/convert-motion.mjs";
import { valueAt } from "../../scripts/platforms/started-values.mjs";
import { bounceMotion } from "./motion-bounce.mjs";
import { overscrollMotion } from "./motion-overscroll.mjs";
import { pulledBarMotion } from "./motion-pulled-bar.mjs";
import { simulated } from "./motion-simulations.mjs";
import { snapFling } from "./motion-snap-flings.mjs";
import { springAt } from "./motion-springs.mjs";
import { MotionGap, ruleOf } from "./motion-table.mjs";
import { timingOf } from "./motion-timing.mjs";

const call = (type, args) => ({ type, arguments: args });
const spring = call("SpringDescription", { mass: 1, stiffness: 100, damping: 20 });
const friction = (more) => call("FrictionSimulation", { position: 12, velocity: 1000, drag: 0.135, ...more });
const release = (more) => call("BouncingScrollSimulation", { position: -70, velocity: 0, leadingExtent: 0, trailingExtent: 400, spring, ...more });
const run = (spec) => simulated("Flutter", spec);

test("the clamped simulation follows the independently recorded Flutter positions", () => {
  const file = new URL("../../fixtures/native-motion/samples.json", import.meta.url);
  const { clamped } = JSON.parse(readFileSync(file, "utf8")).flutter;
  assert.ok(clamped.length);
  const from = { syntax: "modifier", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
  for (const { friction, xMin, xMax, samples } of clamped) {
    const convert = (bounds) => {
      const spec = call("ClampedSimulation", { simulation: call("FrictionSimulation", friction), ...bounds });
      const fact = { platform: "Flutter", motion: "animate", input: "widgets.Positioned.top", unit: "dp", from, spec };
      const { animations, unresolved } = convertMotion([fact], { target: "card" });
      assert.deepEqual(unresolved, []);
      return animations[0];
    };
    const clamped = convert({ xMin, xMax });
    samples.forEach(([position], i) => assert.ok(Math.abs(valueAt(clamped, i * 100) - position) < 0.06));
    assert.ok(valueAt(convert({ xMin }), 5000) > xMax);
    assert.equal(valueAt(convert({ xMin, xMax: xMax - 10 }), 5000), xMax - 10);
  }
});

test("a spring snaps on its display tick and retains the incoming value", () => {
  const rest = { velocity: 100, distance: 9, frame: 0.1 };
  const given = { spring, start: 10, end: 0, velocity: 0 };
  const simulation = (tolerance) => run(call("SpringSimulation", { ...given, tolerance }));
  const { timing, frames } = simulation(rest);
  assert.equal(timing.durationMs, 100);
  assert.deepEqual(frames.slice(-2).map((frame) => frame.offset), [1, 1]);
  const state = springAt(timingOf("Flutter", spring).timing.easing, 10, 0, 0.1);
  assert.ok(Math.abs(frames.at(-2).value - state.place) < 1e-12);
  assert.equal(frames.at(-1).value, 0);
  assert.notEqual(simulation({ ...rest, frame: undefined }).timing.durationMs, 100);
  assert.throws(() => simulation({ ...rest, frame: 0 }), MotionGap);
  assert.throws(() => simulation({ ...rest, velocity: undefined }), /velocity/);
});

test("missing and invalid physics are reported only for the leg that needs them", () => {
  const free = release({ position: 60, velocity: 10, spring: undefined });
  assert.ok(run(free).timing.durationMs > 0);
  assert.throws(() => run(release({ spring: undefined })), /animation is not known/);
  assert.throws(() => run(friction({ drag: 1 })), /no end/);
  assert.throws(() => run(friction({ drag: 0.99999 })), /come to rest/);
  assert.throws(() => run(friction({ constantDeceleration: undefined })), /constantDeceleration/);
  for (const velocity of [undefined, NaN, Infinity, "bad"]) assert.throws(() => run(friction({ velocity })), MotionGap);
  assert.deepEqual(run(friction({ velocity: 0 })), { timing: { durationMs: 0 }, frames: [{ offset: 0, value: 12 }, { offset: 1, value: 12 }] });
});

test("a zero-speed snap uses no decay and an exact tie goes forward", () => {
  const rule = ruleOf("Compose", "starts", "LazyListSnapLayoutInfoProviderKt.rememberSnapFlingBehavior");
  const fact = { platform: "Compose", input: "translationX", values: { from: 0 }, velocity: 0, itemSize: 50, frameMs: 16, density: 1 };
  const snap = (more) => snapFling({ ...fact, snapPoints: [-20, 20], ...more }, { ...rule, decay: { type: "wrong" } });
  assert.equal(snap().frames.at(-1).value, 20);
  assert.equal(snap({ snapPoints: [-20, 30] }).frames.at(-1).value, -20);
  assert.deepEqual(snap({ snapPoints: [0] }).frames, [{ offset: 0, value: 0 }, { offset: 1, value: 0 }]);
  assert.throws(() => snap({ velocity: 500 }), /wrong/);
  assert.throws(() => snap({ snapPoints: undefined }), /snapPoints/);
  for (const frameMs of [0, -1, NaN, Infinity]) assert.throws(() => snap({ frameMs }), MotionGap);
});

test("a pull only measures selected effects and keeps the original trigger", () => {
  const rule = ruleOf("Flutter", "widgets", "FlexibleSpaceBar");
  const trigger = { read: () => 0 };
  const fact = { role: "background", spec: release(), trigger };
  const bar = (stretchModes, extra) => pulledBarMotion("Flutter", rule, { stretchModes }, { ...fact, ...extra });
  const [blur] = bar(["StretchMode.blurBackground"]);
  assert.equal(blur.trigger, trigger);
  assert.equal(blur.part.id, "blur");
  assert.equal(blur.tracks[0].keyframes[0].value.value, 7);
  assert.deepEqual(bar([]), []);
  assert.throws(() => bar(["StretchMode.zoomBackground"]), /height/);
  const [grown] = bar(["StretchMode.zoomBackground"], { extent: 150 });
  assert.equal(grown.tracks[0].keyframes[0].value.value, 220);
  assert.deepEqual(bar(["StretchMode.zoomBackground"], { extent: 150, spec: release({ position: 0 }) }), []);
});

test("a pinch uses the application timing only when the view returns from past a limit", () => {
  const values = { minimumZoomScale: 1, maximumZoomScale: 2, bouncesZoom: true };
  const calls = [];
  const back = (...args) => { calls.push(args); return { durationMs: 240 }; };
  const pinch = (more) => bounceMotion("iOS", values, { pinch: { scale: 4, drawn: 2, ...more } }, back)[0];
  assert.equal(pinch({ isHeld: true }).timing.durationMs, 0);
  assert.equal(pinch({ scale: 1.5 }).timing.durationMs, 0);
  assert.equal(pinch().timing.durationMs, 240);
  assert.deepEqual(calls, [[3, 2]]);
  assert.throws(() => pinch({ drawn: 0 }), MotionGap);
});

test("glow endpoints cap speed and the stretch keeps the gesture on the selected axis", () => {
  const rule = ruleOf("Compose", "widgets", "overscroll");
  const trigger = { gesture: Symbol() };
  const edge = (apiLevel, velocity, side = "right") => overscrollMotion("Compose", rule, {}, { apiLevel, trigger, impact: { velocity, side, length: 2000 } })[0];
  assert.equal(edge(30, 0).timing.durationMs, 602.15);
  assert.deepEqual(edge(30, -20000), edge(30, 10000));
  const stretched = edge(31, 4000);
  assert.equal(stretched.trigger, trigger);
  const operation = stretched.tracks[0].keyframes[2].value.operations[0];
  assert.ok(operation.x < 0 && operation.y === 0);
  assert.equal(edge(31, 0).timing.durationMs, 0);
  assert.throws(() => edge(31, 4000, "wrong"), /side/);
});
