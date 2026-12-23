// What a view that moves by itself shows at rest.
import assert from "node:assert/strict";
import test from "node:test";
import { controlTree } from "./controls.mjs";

const location = { file: "app", line: 1, column: 1 };
const tree = (type, args, ...calls) => controlTree({ platform: "ios", type, arguments: args, calls: calls.map((name) => ({ name, arguments: {} })), location }, () => ({ style: [], unresolvedStyle: [] }));
const open = ({ unresolvedStyle = [] }) => unresolvedStyle.map(({ reason }) => reason);
const shown = (args, ...calls) => tree("UIKit.UIImageView", args, ...calls).props?.src.value;

test("a view shows the picture that its state names, in any order of the arguments", () => {
  const all = { image: "still", highlightedImage: "lit", animationImages: ["a", "b"], highlightedAnimationImages: ["c", "d"] };
  for (const args of [all, Object.fromEntries(Object.entries(all).reverse())]) {
    assert.equal(shown(args), "still");
    assert.equal(shown({ ...args, isHighlighted: true }), "lit");
    assert.equal(shown({ ...args, isAnimating: true }), "a");
    assert.equal(shown({ ...args, isAnimating: true, isHighlighted: true }), "c");
  }
});

test("a view without a list of its own for the state shows the other one", () => {
  assert.equal(shown({ animationImages: ["a"], isAnimating: true, isHighlighted: true }), "a");
  assert.equal(shown({ image: "still", isHighlighted: true }), "still");
  assert.equal(shown({ image: "still", isAnimating: true }), "still");
  assert.equal(shown({ image: "still", animationImages: ["a"] }, "startAnimating", "stopAnimating"), "still");
});

test("pictures that nobody gave stay open", () => {
  assert.match(open(tree("UIKit.UIImageView", { image: { type: "UIKit.UIImage", arguments: { _: "walk", duration: 1 } } }))[0], /argument/);
  assert.match(open(tree("UIKit.UIImageView", { animationImages: [], isAnimating: true }))[0], /animationImages/);
});

test("a spinner that stands still is hidden unless it says otherwise", () => {
  const display = (args) => (tree("UIKit.UIActivityIndicatorView", args).style ?? []).map(({ value }) => value.value);
  assert.deepEqual(display({ isAnimating: false }), ["none"]);
  assert.deepEqual(display({ isAnimating: false, hidesWhenStopped: false }), []);
  assert.deepEqual(display({ isAnimating: true }), []);
});
