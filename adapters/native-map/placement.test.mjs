import assert from "node:assert/strict";
import test from "node:test";
import { siblingConstraint, marginsOf } from "./relative-layout.mjs";
import { composeRules } from "./compose-places.mjs";
import { gtkSizeRules } from "./gtk-sizes.mjs";
import { alignmentDimensions, withOwnConstraints } from "./auto-layout-tree.mjs";
import { framesOf } from "./compositional-frames.mjs";
import { withSurroundings } from "./surroundings.mjs";

const like = (path, value, more) => ({ path, value, ...more });

test("a relative margin with no direction leaves the physical edge open", () => {
  const read = (name) => name === "layout_marginStart" ? { value: 7, unit: "dp" } : undefined;
  assert.equal(marginsOf(read).left, undefined);
  assert.equal(marginsOf(read, "rtl").right, 7);
  const rules = [{ name: "layout_alignLeft", id: "a", margins: {} }];
  assert.equal(siblingConstraint(rules, read), undefined);
  assert.equal(siblingConstraint(rules, read, "rtl"), "left = #a.left, top = parent.top");
});

test("a tab centers its content and needs no lookup for a supplied position", () => {
  const value = { currentTabPosition: { left: 1.125, width: 53, contentWidth: 22 }, matchContentSize: true };
  const { gives } = composeRules.tabPlace({ rule: { gives: { width: "width", offset: "offset" } }, read: [{ value }], around: assert.fail, like });
  assert.equal(gives[0].value, 22);
  assert.deepEqual(gives[1].value.x, { value: 16.625, unit: "dp" });
});

test("a fixed column count needs no child measurements", () => {
  const rule = { limits: ["low", "high"], gives: "columns" };
  const { gives } = gtkSizeRules.fittingColumns({ rule, given: (key) => key === "columns" ? undefined : 3, near: assert.fail, around: assert.fail, like });
  assert.equal(gives[1].model.value.tracks.length, 3);
});

test("an alignment inset keeps the dimension constraint with its source", () => {
  const from = { file: "ui.swift" };
  const fact = { platform: "iOS", path: "UIKit.NSLayoutDimension.constraint(equalToConstant:)", value: { self: { item: "self", attribute: "height" } }, from };
  const inset = { platform: "iOS", path: "UIKit.UIView.alignmentRectInsets" };
  const [one, other] = alignmentDimensions([fact, inset]);
  assert.equal(one.path, "UIKit.UIView.constraints");
  assert.equal(one.from, from);
  assert.equal(other, inset);
});

test("a parent constraint follows its child into a slot, keeping its source", () => {
  const from = { line: 4 };
  const fact = { platform: "macOS", path: "AppKit.NSView.constraints", value: [{ args: { item: "#b", other: "self" } }], from };
  const root = withOwnConstraints({ facts: [fact], slots: { body: [{ id: "b" }] } });
  const [moved] = root.slots.body[0].facts;
  assert.equal(moved.from, from);
  assert.deepEqual(moved.value, [{ args: { item: "self", other: "superview" } }]);
  assert.deepEqual(root.facts, []);
});

test("a custom collection group requires its application's frames", () => {
  const dimension = { type: "absolute", arguments: { _: 18 } };
  const layoutSize = { arguments: { widthDimension: dimension, heightDimension: dimension } };
  const group = { type: "custom", arguments: { layoutSize } };
  const layout = { arguments: { section: { arguments: { group } } } };
  assert.throws(() => framesOf(layout, [1], { width: 72, height: 72 }), /application's own code/);
  group.arguments.itemProvider = [{ frame: [1.25, -1.25, 8.5, 12], zIndex: 5 }];
  const [item] = framesOf(layout, [1], { width: 72, height: 72 }).sections[0].items;
  assert.deepEqual(item.frame, { x: 1.5, y: -1, width: 8.5, height: 12 });
  assert.equal(item.z, 5);
});

const flutter = (path, value, from) => ({ platform: "Flutter", path, value, from });

test("the declared scroll axis wins before direction and density are requested", () => {
  const compose = (path, value) => ({ platform: "Compose", path: `androidx.compose.${path}`, value });
  const from = { file: "List.kt" };
  const move = { ...compose("foundation.ScrollState.scrollTo", 9), from, owner: "row", unit: "px" };
  const row = compose("foundation.ScrollKt.horizontalScroll", true);
  const column = compose("foundation.ScrollKt.verticalScroll", true);
  const rtl = compose("ui.platform.CompositionLocalsKt.LocalLayoutDirection", "rtl");
  const density = compose("ui.platform.CompositionLocalsKt.LocalDensity", 2);
  const [vertical] = withSurroundings([move, row, column], [density]);
  assert.deepEqual(vertical.model, { property: "initialScrollOffsetY", value: { kind: "length", unit: "dp", value: 4.5 } });
  assert.equal(vertical.from, from);
  assert.equal(vertical.owner, "row");
  assert.equal(vertical.unit, undefined);
  const [failed] = withSurroundings([move, row], [rtl]);
  assert.equal(failed.problem, "The content begins at the right, and the facts do not include its width");
  assert.equal(failed.from, from);
  assert.equal(failed.value, undefined);
  assert.equal(failed.model, undefined);
  assert.deepEqual(withSurroundings([{ ...move, value: 0 }, row]), [row]);
});

test("an anchor consumes only the last padding and preserves unrelated edges", () => {
  const from = { file: "view.dart" };
  const anchor = flutter("widgets.Viewport.anchor", 0.5, from);
  const viewport = flutter("widgets.ScrollMetrics.viewportDimension", 65);
  const padding = (top) => flutter("widgets.Padding.padding", { top, right: { value: 4, unit: "dp" } });
  const earlier = padding(9);
  const [first, added] = withSurroundings([earlier, anchor, padding(3)], [viewport]);
  assert.deepEqual(first, earlier);
  assert.deepEqual(added.value, { top: { value: 35.5, unit: "dp" }, right: { value: 4, unit: "dp" } });
  assert.equal(added.from, from);
  const [failed, untouched] = withSurroundings([anchor, padding(NaN)], [viewport]);
  assert.equal(failed.problem, "padding is not one number");
  assert.equal(failed.from, from);
  assert.ok(Number.isNaN(untouched.value.top));
});

test("the screen scope is checked only when requested and before the minimum", () => {
  assert.deepEqual(withSurroundings([flutter("material.Scaffold.primary", false)]), []);
  const primary = flutter("material.Scaffold.primary", true);
  const [part] = withSurroundings([primary], [flutter("widgets.MediaQueryData.padding", { top: 6, bottom: 14 })]);
  assert.equal(part.on, "appBar");
  assert.deepEqual(part.value, { top: { value: 6, unit: "dp" } });
  const minimum = flutter("widgets.SafeArea.minimum", { left: "wrong" });
  const [failed] = withSurroundings([minimum], [flutter("widgets.MediaQueryData.padding", { right: Infinity })]);
  assert.equal(failed.problem, "widgets.MediaQueryData.padding is not four lengths");
  assert.equal(failed.value, undefined);
});

test("a carousel retains the controller source and reads across a group boundary", () => {
  const from = { file: "gallery.dart" };
  const controller = flutter("material.CarouselController.initialItem", 2, from);
  const extent = flutter("material.CarouselView.itemExtent", 1);
  const viewport = flutter("widgets.ScrollMetrics.viewportDimension", 258);
  const result = withSurroundings([controller, extent], [viewport]);
  const sizes = result.filter(({ path }) => path === "widgets.SizedBox.width");
  assert.equal(sizes.length, 258);
  assert.equal(sizes[0].on, "item-3");
  assert.equal(sizes[257].on, "item-260");
  assert.equal(sizes[257].from, from);
  assert.equal(sizes[257].unit, "dp");
  assert.equal(sizes[257].value, 1);
});

test("a clip takes the radius only after a positive overlap resolves", () => {
  const clip = flutter("widgets.SliverClipRRect.clipOverlap", "preserveShape");
  const radius = flutter("widgets.SliverClipRRect.borderRadius", { "topRight.y": 10 });
  const around = (overlap) => [
    flutter("rendering.SliverConstraints.crossAxisExtent", 100),
    flutter("rendering.SliverGeometry.scrollExtent", 40),
    flutter("rendering.SliverConstraints.scrollOffset", 0),
    flutter("rendering.SliverConstraints.overlap", overlap),
  ];
  assert.deepEqual(withSurroundings([clip, radius], around(0)), [radius]);
  const visible = withSurroundings([clip, radius], around(50));
  assert.equal(visible.length, 1);
  assert.equal(visible[0].value.roundRect.rect.top, 30);
  const [failed, retained] = withSurroundings([clip, radius], around("bad"));
  assert.equal(failed.problem, "rendering.SliverConstraints.overlap is not one number");
  assert.deepEqual(retained, radius);
});

test("a physical bound distinguishes the infinity keyword from division by zero", () => {
  const min = flutter("dart:ui.ViewConstraints.minWidth", 4);
  const max = flutter("dart:ui.ViewConstraints.maxWidth", "infinity");
  const ratio = flutter("widgets.MediaQueryData.devicePixelRatio", -0);
  const [limits] = withSurroundings([min, max], [ratio]);
  assert.deepEqual(limits.value, { minWidth: { value: -Infinity, unit: "dp" }, maxWidth: { value: "infinity" } });
});
