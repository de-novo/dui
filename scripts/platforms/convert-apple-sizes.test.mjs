// Sizes and places of SwiftUI views that follow from the room around them, against the plain
// frames with which SwiftUI draws the same picture (NSHostingView, macOS 26.5, a room of 200 by
// 120 points). fixtures/native-surroundings proves that each fact around the view is needed.
import assert from "node:assert/strict";
import test from "node:test";
import { convertCase } from "./surroundings-proofs.mjs";

const V = "SwiftUICore.View.";
const U = "SwiftUI.View.";
const v = (value) => ({ value });
const dp = (value) => ({ value, unit: "dp" });
const room = { width: 200, height: 120 };
const AROUND = [["SwiftUICore.GeometryProxy.size", room], ["SwiftUI.ScrollGeometry.containerSize", room]];
const convert = (path, value, more, around = AROUND) => convertCase({ platform: "iOS", facts: [[path, value, more]], around })[0];
/** The lengths an element gets, or why it stays open. */
const lengths = (...call) => {
  const { style, open } = convert(...call);
  return open ? open[0] : Object.fromEntries(style.filter(([, value]) => value.kind === "length").map(([property, value]) => [property, value.value]));
};

test("a ratio fits into the offered room, or fills it", () => {
  const ratio = (aspectRatio, contentMode, around) => lengths(`${V}aspectRatio(_:contentMode:)`, { ...(aspectRatio ? { aspectRatio: v(aspectRatio) } : {}), contentMode: v(contentMode) }, undefined, around);
  assert.deepEqual(ratio(4, "fit"), { width: 200, height: 50 });
  assert.deepEqual(ratio(0.5, "fit"), { width: 60, height: 120 });
  assert.deepEqual(ratio(0.5, "fill"), { width: 200, height: 400 });
  assert.deepEqual(ratio({ width: 8, height: 2 }, "fit"), { width: 200, height: 50 });
  assert.match(ratio(undefined, "fit"), /its content decides/);
  assert.match(ratio(4, "fit", []), /GeometryProxy.size/);
});

test("a share of the container counts the space between its parts", () => {
  const share = (more) => lengths(`${U}containerRelativeFrame(_:count:span:spacing:alignment:)`, { _: v("horizontal"), count: v(4), spacing: v(10), ...more });
  assert.deepEqual([share({ span: v(1) }), share({ span: v(3) })], [{ width: 42.5 }, { width: 147.5 }]);
  assert.deepEqual(lengths(`${U}containerRelativeFrame(_:alignment:)`, { _: v(["horizontal", "vertical"]) }), room);
  const code = `${U}containerRelativeFrame(_:alignment:_:)`;
  assert.deepEqual(lengths(code, { _: v("horizontal"), result: v({ width: 60 }) }), { width: 60 });
  assert.match(lengths(code, { _: v("horizontal") }), /its result is not given/);
});

test("a position is the middle of the view", () => {
  const at = { x: dp(50), y: dp(40) };
  const size = { width: 20, height: 10 };
  assert.deepEqual(lengths(`${V}position(x:y:)`, at, { size }), { left: 40, top: 35, ...size });
  assert.deepEqual(lengths(`${V}position(_:)`, { position: v(at) }, { size }), { left: 40, top: 35, ...size });
  assert.match(lengths(`${V}position(x:y:)`, at), /laid-out size/);
});

test("a guide moves a view against the largest one of its stack", () => {
  const guide = (result, largest, name = "leading") => lengths(`${V}alignmentGuide(_:computeValue:)`, { _: v(name), result: v(result) }, undefined, [["SwiftUICore.ViewDimensions", largest]]);
  // Beside others at 0, a view at -15 starts 15 further in, and one at 15 pushes them.
  assert.deepEqual([guide(-15, 0), guide(15, 15), guide(0, 15)], [{ paddingStart: 15 }, { paddingStart: 0 }, { paddingStart: 15 }]);
  assert.match(guide(5, 5, "center"), /its content decides/);
});
