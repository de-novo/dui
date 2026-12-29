// The dimmed tint, the kept margins, turned bounds and the edges of the safe area of Apple
// views, beside what UIKit and AppKit 26.5 gave for the same values.
import assert from "node:assert/strict";
import { test } from "node:test";
import { convertCase } from "../../adapters/native-map/context-proof.mts";

const VIEW = "UIKit.UIView.";
function converted(platform, facts, around = []) {
  const [{ style = [], open = [], on } = {}] = convertCase({ platform, facts, around });
  return { ...Object.fromEntries(style), open, on };
}

test("a dimmed tint is the gray of the same light", () => {
  const tint = (color, mode = "dimmed") => converted("iOS", [[`${VIEW}tintColor`, color], [`${VIEW}tintAdjustmentMode`, mode]]).accentColor?.value;
  const measured = { "255,0,0": "#828282", "0,255,0": "#dcdcdc", "0,0,255": "#464646", "255,255,0": "#f8f8f8", "128,128,128": "#808080", "230,153,51": "#ababab" };
  for (const [color, gray] of Object.entries(measured)) assert.equal(tint([...color.split(",").map(Number), 255]), `${gray}cc`, color);
  assert.equal(tint([255, 0, 0, 255], "normal"), "#ff0000ff");
});

test("a view keeps the margins of the view above it where it lies inside them", () => {
  const sides = (top, left, bottom, right) => ({ top, left, bottom, right });
  const kept = (own, frame) => {
    const facts = [[`${VIEW}preservesSuperviewLayoutMargins`, true], [`${VIEW}layoutMargins`, own], ["UIKit.UIStackView.isLayoutMarginsRelativeArrangement", true]];
    const around = [[`${VIEW}layoutMargins`, sides(20, 30, 20, 30)], [`${VIEW}frame`, frame], [`${VIEW}bounds`, { width: 200, height: 100 }]];
    const { paddingTop, paddingBottom, paddingStart, paddingEnd } = converted("iOS", facts, around);
    return [paddingTop, paddingStart, paddingBottom, paddingEnd].map(({ value }) => value);
  };
  const frame = { x: 10, y: 5, width: 180, height: 90 };
  const points = (...values) => sides(...values.map((value) => ({ value, unit: "dp" })));
  assert.deepEqual(kept(points(8, 8, 8, 8), frame), [15, 20, 15, 20]);
  assert.deepEqual(kept(points(50, 8, 8, 8), frame), [50, 20, 15, 20]);
  assert.deepEqual(kept(points(8, 8, 8, 8), { x: 40, y: 30, width: 120, height: 40 }), [8, 8, 8, 8]);
});

test("turned bounds turn the content about the corner of the origin", () => {
  const { transform, transformOriginY, on } = converted("macOS", [["AppKit.NSView.boundsRotation", 30]]);
  assert.equal(on, "content");
  assert.deepEqual([transform.operations[0].rotate.degrees, transformOriginY.value], [-30, 100]);
  assert.deepEqual(converted("macOS", [["AppKit.NSView.boundsRotation", 0]]).open, []);
});

test("edges without the safe area say nothing of an open keyboard", () => {
  const facts = [["SwiftUICore.View.edgesIgnoringSafeArea(_:)", "bottom"]];
  const beside = (height) => converted("iOS", facts, [["UIKit.UIResponder.keyboardFrameEndUserInfoKey", { x: 0, y: 500, width: 390, height }]]);
  assert.equal(beside(0).safeAreaInsets.value, "container bottom");
  assert.match(beside(300).open[0], /keyboard/);
});

test("private content is marked for a redaction", () => {
  const sensitive = ["SwiftUICore.View.privacySensitive(_:)", true];
  assert.equal(converted("iOS", [sensitive]).contentPrivacy.value, "sensitive");
  assert.equal(converted("macOS", [["SwiftUICore.View.privacySensitive(_:)", false]]).contentPrivacy.value, "none");
});
