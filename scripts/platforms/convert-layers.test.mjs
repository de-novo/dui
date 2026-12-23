// Layer animations of Core Animation and keyframe tracks of SwiftUI, and what the converter says about those it cannot write.
// crates/dui-core/tests/native_motion.rs compares the same animations with what was recorded.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertMotion } from "./convert-motion.mjs";

const read = (path) => JSON.parse(readFileSync(new URL("../../" + path, import.meta.url), "utf8"));
const { gaps } = read("rules/input/motion.v1.json");
const recorded = ["uikit-layers", "swiftui-tracks", "swiftui-customs"].flatMap((name) => read(`fixtures/native-motion/${name}.json`).rows);
const from = { syntax: "modifier", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
const convert = (facts) => convertMotion(facts.map((fact) => ({ from, platform: "iOS", ...fact })), { target: "card" });
const call = (type, given = {}) => ({ type, arguments: given });
const size = { width: 100, height: 40 };
const transition = (value, more) => convert([{ motion: "transition", transition: value, size, ...more }]);
const reason = ({ animations, unresolved }) => {
  assert.deepEqual(animations, []);
  return unresolved[0].reason;
};

const plain = (value) => JSON.parse(JSON.stringify(value));

test("the recorded layers and tracks are compared with the animations that the converter writes", () => {
  for (const { name, facts, animations } of recorded) assert.deepEqual(plain(convert(facts).animations), animations, name);
});

test("samples of an animation begin at 0 and go on in time", () => {
  const sampled = (samples) => convert([{ motion: "animate", input: "opacity", values: { from: 0, to: 1 }, spec: call("CustomAnimation", { samples }) }]);
  const [{ timing }] = sampled([[0, 0], [0.1, 0.7], [0.2, 0.9]]).animations;
  assert.equal(timing.durationMs, 200);
  assert.deepEqual(timing.easing.points, [[0, 0], [0.5, 0.7], [1, 0.9], [1, 1]].map(([input, output]) => ({ input, output })));
  for (const samples of [[[0.1, 0], [0.2, 1]], [[0, 0], [0.2, 0.5], [0.1, 1]]]) assert.match(reason(sampled(samples)), /order of time/);
  assert.equal(reason(sampled([[0, 1]])), gaps.noDuration);
});

test("a page that curls is a gap", () => {
const names = ["UIView.transitionCurlUp", "UIModalTransitionStyle.partialCurl", "UIViewController.Transition.partialCurl"];
  for (const name of names) assert.equal(reason(transition(name)), `${gaps.curl}: ${name}`);
});

test("a flip needs the size of the element", () => {
  const flip = call("UIView.transition", { duration: 1, options: ["transitionFlipFromLeft"] });
  assert.match(reason(transition(flip, { size: undefined })), /size of the element/);
});

test("a transition without a named way shows the new content at once", () => {
  const { animations, unresolved } = transition(call("UIView.transition", { duration: 1, options: ["curveLinear"] }));
  assert.deepEqual([animations, unresolved], [[], []]);
});

const track = (keyframes, initialValue = 0) => convert([{ motion: "animate", input: "transform.translation.x", spec: call("KeyframeTrack", { initialValue, keyframes }) }]);
const CUBIC = call("CubicKeyframe", { to: 3, duration: 1 });

test("a cubic keyframe beside a curve without a usable speed is a gap", () => {
  const curve = call("UnitCurve.bezier", { startControlPoint: { x: 0.5, y: 0.1 }, endControlPoint: { x: 1, y: 1 } });
  assert.equal(reason(track([call("LinearKeyframe", { to: 1, duration: 1, timingCurve: curve }), CUBIC])), gaps.keyframeSpeed);
});

test("a cubic keyframe needs the value before it", () => {
  assert.equal(reason(track([CUBIC], null)), gaps.trackValues);
});
