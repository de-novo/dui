// The filters and the mask of layers and views on macOS, the appearance, grids and hidden
// views of a stack. What a filter mixes was measured with CARenderer on macOS 26.5.
import assert from "node:assert/strict";
import { test } from "node:test";
import { convertCase } from "../../adapters/native-map/context-proof.mts";

function converted(path, value, around = [], platform = "macOS", more = {}) {
  const [{ style = [], open = [] } = {}] = convertCase({ platform, facts: [[path, value, more]], around });
  return { ...Object.fromEntries(style), open };
}
const filter = (name, inputs = {}) => ({ type: "CoreImage.CIFilter", arguments: { name, ...inputs } });
const LAYER = "QuartzCore.CALayer.";

test("a blend mode by name is a mode of the model, a filter object mixes linear light", () => {
  const blend = (value) => converted(`${LAYER}compositingFilter`, value);
  assert.equal(blend("multiplyBlendMode").blendMode.value, "multiply");
  assert.equal(blend("colorDodgeBlendMode").blendMode.value, "color-dodge");
  assert.equal(blend(filter("CILightenBlendMode")).blendMode.value, "lighten");
  assert.match(blend(filter("CIMultiplyBlendMode")).open[0], /linear light/);
  assert.match(blend("sparkleBlendMode").open[0], /no blend mode/);
  assert.deepEqual(blend(null), { open: [] });
});

test("a Gaussian blur is a blur, a filter of a color is named", () => {
  const filters = (value) => converted(`${LAYER}filters`, value);
  const blur = (value) => ({ kind: "blur", radius: { value, unit: "dp" } });
  assert.deepEqual(filters([filter("CIGaussianBlur", { inputRadius: 3 }), filter("CIGaussianBlur")]).filter.operations, [blur(3), blur(10)]);
  assert.equal(filters([]).filter.value, "none");
  assert.match(filters([filter("CIColorInvert")]).open[0], /CIColorInvert changes linear light/);
});

test("the mask of a material is stretched, but not the parts at its caps", () => {
  const mask = (value) => converted("AppKit.NSVisualEffectView.maskImage", { path: "round.png", ...value });
  assert.equal(mask({}).maskLayers.layers[0].paint.reference.path, "round.png");
  const { slice, width } = mask({ scale: 2, capInsets: { top: 8, left: 4, bottom: 8, right: 4 } }).maskBorder;
  assert.deepEqual([slice.top, slice.left, width.top.value, width.left.value], [16, 8, 8, 4]);
  assert.match(mask({ resizingMode: "tile" }).open[0], /repeats from a corner/);
});

test("an appearance is a color scheme for the view and all it holds", () => {
  for (const path of ["AppKit.NSApplication.appearance", "AppKit.NSAppearanceCustomization.appearance"]) {
    assert.equal(converted(path, "darkAqua").colorScheme.value, "dark");
    assert.equal(converted(path, "aqua").colorScheme.value, "light");
    assert.equal(converted(path, "accessibilityHighContrastAqua").open.length, 1);
  }
  const traits = (value) => converted("UIKit.UIView.traitOverrides", value, [], "iOS");
  assert.equal(traits({ userInterfaceStyle: { value: "dark" } }).colorScheme.value, "dark");
  assert.equal(traits({ userInterfaceStyle: { value: "dark" }, displayScale: { value: 3 } }).open.length, 1);
});

test("a hidden view leaves its stack unless the stack keeps its room", () => {
  const hidden = (detaches) => converted("AppKit.NSView.hidden", true, detaches === undefined ? [] : [["AppKit.NSStackView.detachesHiddenViews", detaches]], "macOS", { parent: "row" });
  assert.equal(hidden(undefined).display.value, "none");
  assert.equal(hidden(true).display.value, "none");
  assert.deepEqual(hidden(false), { visibility: { kind: "keyword", value: "hidden" }, open: [] });
});

test("grid rows and columns give their cells a width and a baseline", () => {
  const { width, boxSizing } = converted("AppKit.NSGridColumn.width", { value: 80, unit: "dp" });
  assert.deepEqual([width.value, boxSizing.value], [80, "border-box"]);
  assert.equal(converted("AppKit.NSGridRow.rowAlignment", "firstBaseline").alignItems.value, "baseline");
  assert.equal(converted("AppKit.NSGridCell.rowAlignment", "firstBaseline").alignSelf.value, "baseline");
  assert.deepEqual(converted("AppKit.NSGridCell.rowAlignment", "inherited"), { open: [] });
  assert.equal(converted("AppKit.NSGridRow.rowAlignment", "lastBaseline").open.length, 1);
});

test("text without a side follows its writing direction or the language of the user", () => {
  const path = "UIKit.NSTextLayoutManager.resolvesNaturalAlignmentWithBaseWritingDirection";
  const side = (value, direction) => converted(path, value, direction ? [["UIKit.UIApplication.userInterfaceLayoutDirection", direction]] : [], "iOS", { direction: "ltr" });
  assert.deepEqual(side(true), { open: [] });
  assert.deepEqual(["leftToRight", "rightToLeft"].map((direction) => side(false, direction).textAlign.value), ["start", "end"]);
  assert.match(side(false).open[0], /language of the user/);
});

test("a rendering attribute paints its run, and one that moves text is reported", () => {
  const added = (name, value) => converted("UIKit.NSTextLayoutManager.addRenderingAttribute(_:value:for:)", { _: { value: name }, value: { value } }, [], "iOS");
  assert.ok(added("backgroundColor", [255, 221, 0, 255]).open.length === 0);
  assert.match(added("kern", 4).open[0], /only paints/);
});

test("the textured ground of a scrubber has a darker stripe at every fourth point", () => {
  // Measured on macOS 26.5: the stripes begin at the left edge of the scrubber, in both appearances.
  const { fillLayers, open } = converted("AppKit.NSScrubber.backgroundColor", { api: "AppKit.NSColor.scrubberTexturedBackgroundColor" });
  const { repeating, stops } = fillLayers.layers[0].paint;
  assert.equal(repeating, true);
  assert.deepEqual(stops.map(({ color, start, end }) => [color, start.value, end.value]), [["#444444", 0, 3], ["#333333", 3, 4]]);
  assert.deepEqual(open, []);
  assert.equal(converted("AppKit.NSScrubber.backgroundColor", [1, 2, 3, 255]).background.value, "#010203ff");
});
