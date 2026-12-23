// Layer animations of Core Animation, and what the converter says about those it cannot write.
// crates/dui-core/tests/native_motion.rs compares the same animations with the recorded layers.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertMotion } from "./convert-motion.mjs";

const read = (path) => JSON.parse(readFileSync(new URL("../../" + path, import.meta.url), "utf8"));
const { gaps } = read("rules/input/motion.v1.json");
const { rows } = read("fixtures/native-motion/uikit-layers.json");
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

test("the recorded layers are compared with the animations that the converter writes", () => {
  for (const { name, facts, animations } of rows) assert.deepEqual(plain(convert(facts).animations), animations, name);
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
