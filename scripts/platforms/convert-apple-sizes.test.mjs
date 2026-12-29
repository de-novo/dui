// Sizes and places of SwiftUI views that follow from the room around them, against the plain
// frames with which SwiftUI draws the same picture (NSHostingView, macOS 26.5, a room of 200 by
// 120 points). fixtures/native-surroundings proves that each fact around the view is needed.
import assert from "node:assert/strict";
import test from "node:test";
import { convertCase } from "../../adapters/native-map/context-proof.mts";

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

// Converter checks against the SwiftUI 26.5 interface, without a host layout.
// Lazy grids have separate spacing between items and between lines.
test("unknown or unequal item spacing leaves just that gap open", () => {
  for (const [axis, field, gap, other, template] of [
    ["H", "rows", "rowGap", "columnGap", "gridTemplateRows"],
    ["V", "columns", "columnGap", "rowGap", "gridTemplateColumns"],
  ]) {
    const path = `SwiftUI.Lazy${axis}Grid.init(${field}:alignment:spacing:pinnedViews:content:)`;
    for (const gaps of [[null], [null, 2], [3, 4, null]]) {
      const items = gaps.map((spacing) => ({
        api: "SwiftUI.GridItem.init(_:spacing:alignment:)",
        args: spacing === null ? {} : { spacing: dp(spacing) },
      }));
      const { style, open } = convert(path, { [field]: v(items), spacing: dp(11) }, undefined, []);
      const values = Object.fromEntries(style);
      assert.equal(values.display.value, "grid");
      assert.deepEqual(values[template].tracks, gaps.map(() => ({ min: dp(10), max: { fr: 1 } })));
      assert.deepEqual(values[other], { kind: "length", ...dp(11) });
      assert.equal(values[gap].kind, "unresolved");
      assert.deepEqual(open, [values[gap].reason]);
      assert.match(open[0], /spacing between adjacent tracks/);
    }
  }
});

test("a text block width accounts only for its own selected type", () => {
  const width = "AppKit.NSTextBlock.contentWidth";
  const type = width + "ValueType";
  const point = [width, 34, { unit: "dp" }];
  const convertWidth = (...facts) => convertCase({ platform: "macOS", facts });
  const orphan = [type, "percentageValueType"];
  const [{ open }] = convertWidth(orphan);
  assert.match(open[0], /one component/);
  const [base, part] = convertWidth(orphan, [width, 34, { state: "selected" }]);
  assert.deepEqual(base.open, open);
  assert.equal(part.style[0][1].unit, "percent");
  const [duplicate] = convertWidth(orphan, point, [type, "absoluteValueType"]);
  assert.deepEqual(duplicate.open, open);
  assert.deepEqual(duplicate.style, [["width", { kind: "length", ...dp(34) }]]);
  assert.deepEqual(convertWidth(point, [type, "absoluteValueType", { unit: "dp" }])[0].open, open);
});

test("automatic line spacing and unequal track spacing keep their own reasons", () => {
  const path = "SwiftUI.LazyVGrid.init(columns:alignment:spacing:pinnedViews:content:)";
  const columns = [1, 3, 5].map((gap) => ({
    api: "SwiftUI.GridItem.init(_:spacing:alignment:)",
    args: { spacing: dp(gap) },
  }));
  const { style, open } = convert(path, { columns: v(columns) }, undefined, []);
  const { columnGap, rowGap } = Object.fromEntries(style);
  assert.match(columnGap.reason, /spacing between adjacent tracks/);
  assert.match(rowGap.reason, /platform's own spacing/);
  assert.deepEqual(open, [columnGap.reason + ". " + rowGap.reason]);
});
