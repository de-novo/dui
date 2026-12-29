// Inputs that found their place in the model in the round of the open rows. Each group names
// the document or source file its expected values come from.
import assert from "node:assert/strict";
import test from "node:test";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";

const from = {
  syntax: "inline",
  text: "test",
  location: { file: "test", line: 1, column: 1, start: 0, end: 4 },
};
const fact = ([input, value, unit, more]) => ({
  platform: input.slice(0, input.indexOf("/")),
  path: input.slice(input.indexOf("/") + 1),
  value,
  ...(unit ? { unit } : {}),
  ...more,
  from,
});
const v = (value, unit) => (unit ? { value, unit } : { value });
const dp = (value) => v(value, "dp");
const api = (name, args) => ({ api: name, ...(args ? { args } : {}) });
const convert = (...facts) => convertElement(facts.map(fact));
const short = (value) =>
  value.kind === "length" ? value.value + value.unit : (value.operations ?? value.value ?? value);
function drawn(...facts) {
  const { style, unresolvedStyle, parts = [] } = convert(...facts);
  const missing = [unresolvedStyle, ...parts.map((part) => part.unresolvedStyle)].flat();
  assert.deepEqual(
    missing.map((item) => item.reason),
    [],
  );
  const all = [style, ...parts.map((part) => part.style)].flat();
  return Object.fromEntries(all.map(({ property, value }) => [property, short(value)]));
}
const open = (...facts) => {
  const { unresolvedStyle, parts = [] } = convert(...facts);
  assert.ok([unresolvedStyle, ...parts.map((part) => part.unresolvedStyle)].flat().length > 0);
};

test("tab stops of a paragraph style: a list, or edits of the twelve default stops", () => {
  const P = "iOS/UIKit.NSMutableParagraphStyle.";
  const tab = (alignment, at, options) =>
    api("UIKit.NSTextTab.init(textAlignment:location:options:)", {
      textAlignment: v(api("UIKit.NSTextAlignment." + alignment)),
      location: dp(at),
      ...(options ? { options: v(options) } : {}),
    });
  const stops = (...facts) => drawn(...facts).tabStops;
  assert.equal(stops([P + "tabStops", []]), "none");
  const list = [P + "tabStops", [tab("center", 120), tab("natural", 40)]];
  assert.equal(stops(list), "start 40px, center 120px");
  assert.equal(stops(list, [P + "removeTabStop(_:)", tab("natural", 40)]), "center 120px");
  assert.equal(
    stops(list, [P + "addTabStop(_:)", tab("center", 80)]),
    "start 40px, center 80px, center 120px",
  );
  // "The default value is an array of 12 left-aligned tabs at 28-point intervals."
  assert.equal(stops([P + "addTabStop(_:)", tab("center", 40)]).split(", ").length, 13);
  // A right tab ends its text at the stop, and a column terminator aligns on it.
  const right = [P + "tabStops", [tab("right", 200)]];
  assert.equal(stops([...right, undefined, { direction: "ltr" }]), "end 200px");
  assert.equal(stops([...right, undefined, { direction: "rtl" }]), "start 200px");
  open(right);
  const terminated = tab("right", 90, { columnTerminators: "." });
  assert.equal(stops([P + "tabStops", [terminated]]), "decimal 90px");
  // PangoTabArray counts 1024 Pango units to a pixel when its positions are not in pixels.
  const pango = { positionsInPixels: false, tabs: [{ alignment: "center", location: 65536 }] };
  assert.equal(stops(["GTK/Label.tabs", pango]), "center 64px");
  assert.equal(stops(["GTK/TextTag.tabs", null]), "none");
});

test("Pango show flags distinguish separators, line breaks and default ignorables", () => {
  const input = "GTK/TextTag.show-spaces";
  const marks = (flags) => drawn([input, flags]).invisibleCharacterMarks;
  assert.equal(marks("none"), "none");
  assert.equal(marks("spaces"), "spaces tabs separators");
  assert.equal(marks("line-breaks"), "line-breaks");
  assert.equal(marks("ignorables"), "ignorables");
  assert.equal(
    marks(["ignorables", "line-breaks", "spaces"]),
    "spaces tabs separators line-breaks ignorables",
  );
  open([input, ["none", "ignorables"]]);
  open([input, ["spaces", "unknown"]]);
});

test("SwiftUI shader effects name the kind of the app's shader", () => {
  for (const on of ["iOS/SwiftUICore.View.", "macOS/SwiftUICore.VisualEffect."]) {
    const effect = (call, more) => drawn([on + call, more ?? null]).shaderEffect;
    assert.equal(effect("colorEffect(_:isEnabled:)"), "color");
    assert.equal(effect("distortionEffect(_:maxSampleOffset:isEnabled:)"), "distortion");
    const off = { isEnabled: v(false) };
    assert.equal(effect("layerEffect(_:maxSampleOffset:isEnabled:)", off), "none");
  }
  assert.equal(drawn(["Qt/Item.layer.effect", "Component"]).shaderEffect, "layer");
  assert.equal(drawn(["Qt/Item.layer.effect", null]).shaderEffect, "none");
});

test("the outline and the viewport of a vector shape", () => {
  const line = { kind: "line", x: 10, y: 0 };
  const segments = (value) => value.clips[0].shape.path.segments;
  const path = drawn(["Android/R.attr.pathData", "M0 0h10z"]).pathData;
  assert.deepEqual(segments(path), [{ kind: "move", x: 0, y: 0 }, line, { kind: "close" }]);
  const nodes = [
    { op: "moveTo", x: 0, y: 0 },
    { op: "lineTo", x: 10, y: 0 },
  ];
  const vector = "Compose/androidx.compose.ui.graphics.vector.";
  assert.deepEqual(segments(drawn([vector + "VectorPath.pathData", nodes]).pathData)[1], line);
  // A circle of a shape layer: arcs become cubic curves.
  const circle = {
    fillType: "nonzero",
    segments: [{ op: "addOval", rect: { left: 0, top: 0, right: 10, bottom: 10 } }],
  };
  const layer = segments(drawn(["iOS/QuartzCore.CAShapeLayer.path", circle]).pathData);
  assert.deepEqual(
    layer.map((s) => s.kind),
    ["move", "cubic", "cubic", "cubic", "cubic", "close"],
  );
  // The y axis of a macOS layer runs up unless the fact says otherwise.
  open(["macOS/QuartzCore.CAShapeLayer.path", circle]);
  const box = drawn(
    [vector + "ImageVector.viewportWidth", 24],
    [vector + "ImageVector.viewportHeight", 12],
  ).vectorViewBox;
  assert.equal(box.clips[0].shape.xywh.height.value, 12);
  open(["Android/R.attr.viewportWidth", 24]);
});

test("safe areas: the regions content extends into, and insets that add to them", () => {
  const area = (input, value, more) => drawn([input, value, undefined, more]).safeAreaInsets;
  const hosting = "iOS/SwiftUI.UIHostingController.safeAreaRegions";
  assert.equal(area(hosting, ["all"]), "auto");
  assert.equal(area(hosting, ["container"]), "keyboard");
  assert.equal(area("macOS/SwiftUI.NSHostingView.safeAreaRegions", []), "all");
  const edges = "iOS/UIKit.UIViewController.edgesForExtendedLayout";
  assert.equal(area(edges, "all"), "container");
  assert.equal(area(edges, ["top", "left"], { direction: "ltr" }), "container top start");
  assert.equal(area(edges, []), "auto");
  assert.equal(area("iOS/UIKit.UIScrollView.contentInsetAdjustmentBehavior", "never"), "container");
  assert.equal(area("macOS/AppKit.NSScrollView.automaticallyAdjustsContentInsets", true), "auto");
  assert.equal(
    drawn(["iOS/SwiftUICore.View.safeAreaPadding(_:_:)", { edges: v("top"), length: dp(8) }]).paddingTop,
    "8dp",
  );
  const more = { top: dp(1), left: dp(2), bottom: dp(3), right: dp(2) };
  assert.equal(drawn(["macOS/AppKit.NSView.additionalSafeAreaInsets", more]).paddingStart, "2dp");
});

test("single values: glass unions, vertical text, grain, image scale and foregrounds", () => {
  const union = "iOS/SwiftUICore.View.glassEffectUnion(id:namespace:)";
  assert.equal(drawn([union, { id: v(1), namespace: v("bar") }]).materialUnion, '"bar 1"');
  assert.deepEqual(drawn([union, { id: v(null) }]), {});
  const container = (spacing) => drawn(["iOS/SwiftUICore.GlassEffectContainer.init(spacing:content:)", { spacing }]).materialUnionDistance;
  assert.deepEqual([container(dp(20)), container(v(null))], ["20dp", "8dp"]);
  const orientation = "macOS/AppKit.NSTextLayoutOrientationProvider.layoutOrientation";
  assert.equal(drawn([orientation, "vertical"]).writingMode, "vertical-rl");
  const backdrop = "Compose/androidx.compose.ui.draw.BackdropBlurScope.grainIntensity";
  assert.equal(drawn([backdrop, 0.2]).grainTexture, 0.2);
  assert.equal(drawn(["iOS/SwiftUICore.ImageRenderer.scale", 2]).imageResolution, 2);
  const front = "Flutter/widgets.Container.foregroundDecoration";
  const paint = (value) => drawn([front, value]).foregroundLayers.layers[0].paint;
  assert.equal(paint({ color: v([0, 0, 0, 64]) }).color, "#00000040");
  open([front, { color: v([0, 0, 0, 64]), borderRadius: dp(8) }]);
});

const at = (side, moved, fallback) => ({
  expression: {
    kind: "sum",
    terms: [
      { kind: "anchor", side, ...(fallback === undefined ? {} : { fallback: { kind: "dimension", value: fallback, unit: "px" } }) },
      ...(moved ? [{ kind: "dimension", value: moved, unit: "px" }] : []),
    ],
  },
  kind: "lengthExpression",
});

test("a follower sits on a point of its target (Flutter RenderFollowerLayer)", () => {
  const L = "Flutter/widgets.CompositedTransformFollower.";
  const link = [
    [L + "targetAnchor", { x: 0, y: 1 }],
    [L + "followerAnchor", { x: 0, y: -1 }],
    [L + "offset", { dx: 0, dy: 6 }],
  ];
  const style = drawn(...link);
  assert.deepEqual(style.left, at("50%", 0, 0));
  assert.deepEqual(style.top, at("100%", 6, -6));
  assert.equal(style.placementVisibility, "always");
  assert.deepEqual(style.transform, [
    { translate: { x: { value: -50, unit: "percent" }, y: { value: 0, unit: "percent" } } },
  ]);
  assert.equal(drawn(...link, [L + "showWhenUnlinked", false]).placementVisibility, "anchor-valid");
});

test("a menu starts at a point of its button (Flutter _MenuLayout)", () => {
  const A = "Flutter/material.MenuAnchor.alignmentOffset";
  const menu = (value, direction) => drawn([A, value, undefined, { direction }]);
  assert.deepEqual(menu({ dx: 8, dy: 4 }, "ltr").left, at("0%", 8));
  assert.deepEqual(menu({ dx: 8, dy: 4 }, "ltr").top, at("100%", 4));
  // `AlignmentDirectional` mirrors the offset: 8 px left of the button's right edge.
  assert.deepEqual(menu({ dx: 8, dy: 4 }, "rtl").right, at("0%", 8));
  open([A, { dx: 8, dy: 4 }]);
  const S = "Flutter/material.SubmenuButton.alignmentOffset";
  const sub = drawn([S, { dx: 0, dy: 0 }, undefined, { direction: "ltr" }]);
  assert.deepEqual([sub.left, sub.top], [at("100%", 0), at("0%", -8)]);
});

test("offsets of popups, badges and tooltips", () => {
  const popup = drawn(["Android/R.attr.dropDownVerticalOffset", 4, "dp"]);
  assert.deepEqual([popup.marginTop, popup.marginBottom, popup.marginStart], ["4dp", "-4dp", "0dp"]);
  const badge = drawn(["Flutter/material.Badge.offset", { dx: 4, dy: -4 }, undefined, { direction: "ltr" }]);
  const terms = ({ expression }) => expression.terms.map(({ value, unit }) => value + unit);
  assert.deepEqual([terms(badge.left), terms(badge.top)], [["100percent", "-12px"], ["0percent", "4px"]]);
  assert.equal(drawn(["Android/R.attr.keyPreviewOffset", -12, "dp"]).marginBottom, "12dp");
  assert.equal(drawn(["Flutter/material.Tooltip.verticalOffset", 24]).marginTop.expression.terms[0].value, 24);
  assert.equal(drawn(["macOS/AppKit.NSPopUpButton.preferredEdge", "maxX"]).anchorPlacement, "right");
});

test("a page places its floating button by name (Compose FabPosition, Flutter FAB locations)", () => {
  const F = "Compose/androidx.compose.material3.ScaffoldKt.Scaffold";
  const named = (name) => ({
    floatingActionButtonPosition: v(api("androidx.compose.material3.FabPosition.Companion." + name)),
  });
  const ltr = { direction: "ltr" };
  const start = drawn([F, named("Start"), undefined, ltr]);
  assert.deepEqual([start.left, start.right], ["16px", "auto"]);
  assert.equal(drawn([F, named("EndOverlay"), undefined, ltr]).bottom, "16px");
  assert.equal(drawn(["Flutter/material.Scaffold.floatingActionButtonLocation", "centerFloat", undefined, ltr]).left, "50percent");
  open(["Flutter/material.Scaffold.floatingActionButtonLocation", "endDocked", undefined, ltr]);
});
