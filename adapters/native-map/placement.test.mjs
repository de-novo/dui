import assert from "node:assert/strict";
import test from "node:test";
import { siblingConstraint, marginsOf } from "./relative-layout.mjs";
import { composeRules } from "./compose-places.mjs";
import { androidWindowRules } from "./android-windows.mjs";
import { composeChoices } from "./compose-choices.mjs";
import { toolbarRules } from "./toolbar-places.mjs";
import { gtkSizeRules } from "./gtk-sizes.mjs";
import { alignmentDimensions, withModelNames, withOwnConstraints } from "./auto-layout-tree.mjs";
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

const android = (path, value, extra) => ({ platform: "Android", path: "R.attr." + path, value, ...extra });
const screen = (width, height) => ({ platform: "Android", path: "android.util.DisplayMetrics.size", value: { width, height } });

test("a duplicate minimum uses the last matching value but retains the first source", () => {
  const from = { file: "window.xml" };
  const owner = "Window";
  const limits = [
    android("windowMinWidthMajor", NaN, { from, owner }),
    android("windowMinWidthMinor", 60),
    android("windowMinWidthMinor", "75", { unit: "percent" }),
  ];
  const result = withSurroundings(limits, [screen(300, 500)]);
  assert.equal(result.length, 1);
  assert.equal(result[0].from, from);
  assert.equal(result[0].owner, owner);
  assert.equal(result[0].path, "R.attr.minWidth");
  assert.equal(result[0].unit, "dp");
  assert.equal(result[0].value, 225);
  const [failed] = withSurroundings(limits, [screen(500, 500)]);
  assert.equal(failed.problem, "R.attr.windowMinWidthMajor is not one number");
  assert.equal(failed.from, from);
  assert.equal(failed.value, undefined);
});

test("strict dimensions reject missing and exceptional numbers while percentages preserve JS arithmetic", () => {
  const one = (value, unit) => withSurroundings([android("windowMinWidthMinor", value, { unit })], [screen(200, 300)])[0];
  for (const bad of [undefined, null, NaN, Infinity, -Infinity, { value: Infinity }, "20"]) {
    assert.equal(one(bad, "dp").problem, "R.attr.windowMinWidthMinor is not one number");
  }
  for (const value of [NaN, Infinity, -Infinity, "bad", undefined]) {
    assert.ok(Object.is(one(value, "percent").value, (200 * value) / 100));
  }
  assert.equal(one(null, "percent").value, 0);
  assert.equal(one({ value: 7 }, "dp").value, 7);
  for (const bad of [undefined, null, NaN, Infinity, -Infinity]) {
    const [failure] = withSurroundings([android("maxAspectRatio", 2)], [screen(200, bad)]);
    assert.equal(failure.problem, "height is not one number");
  }
});

test("disabled window rules never request geometry and a cutout reads bars only for default mode", () => {
  const fixed = { rule: {}, like, around: assert.fail, given: () => false };
  assert.deepEqual(androidWindowRules.betweenBars(fixed), {});
  assert.deepEqual(androidWindowRules.cutout({ ...fixed, given: () => "always" }), {});
  const calls = [];
  const around = (key) => { calls.push(key); return false; };
  assert.deepEqual(androidWindowRules.freeWindow({ ...fixed, rule: { mode: "mode" }, around }), {});
  assert.deepEqual(calls, ["mode"]);
  const [failure] = withSurroundings([android("windowLayoutInDisplayCutoutMode", "default")], [screen(200, 300)]);
  assert.match(failure.problem, /do not include android.view.WindowInsets.displayCutout$/);
  const cut = { platform: "Android", path: "android.view.WindowInsets.displayCutout", value: { left: 6, top: 8 } };
  const [edge] = withSurroundings([android("windowLayoutInDisplayCutoutMode", "shortEdges")], [cut, screen(200, 300)]);
  assert.equal(edge.path, "R.attr.paddingLeft");
  assert.equal(edge.value, 6);
});

test("a bad second measurement cannot leave a partial set of launcher or inset writes", () => {
  for (const bad of [NaN, Infinity, -Infinity, null, "bad"]) {
    const targets = [android("targetCellWidth", 3), android("targetCellHeight", 1)];
    const cell = { platform: "Android", path: "android.appwidget.AppWidgetManager.cellSize", value: { width: 60, height: bad } };
    const failed = withSurroundings(targets, [cell]);
    assert.deepEqual(failed.map(({ problem }) => problem), ["height is not one number", "height is not one number"]);
    const bars = { platform: "Android", path: "android.view.WindowInsets.systemBars", value: { top: 24, bottom: bad } };
    const [result] = withSurroundings([android("windowOptOutEdgeToEdgeEnforcement", true)], [bars]);
    assert.equal(result.problem, "bottom is not one number");
    assert.equal(result.value, undefined);
  }
});

test("a page preserves opaque arguments and a fixed zero emits the shrink reset", () => {
  const opaque = { render() {} };
  opaque.self = opaque;
  const page = (pageSize) => composeRules.pages({
    rule: { gives: { size: "height", fill: "fillHeight", shrink: "shrink" } },
    read: [{ path: "pager", value: { pageSize, opaque } }], like,
  }).gives;
  const fixed = page({ value: 0 });
  assert.equal(fixed[0].value.opaque, opaque);
  assert.deepEqual(fixed.slice(1), [
    { path: "height", value: 0, unit: "dp", on: "page" },
    { path: "shrink", value: 0, on: "page" },
  ]);
  assert.deepEqual(page(undefined).slice(1), [{ path: "fillHeight", value: { fraction: { value: 1 } }, on: "page" }]);
  for (const value of [Infinity, -Infinity, NaN, null, "wrong"]) assert.throws(() => page(value), /pageSize is not one number/);
});

test("tab lookup uses a one-based key and a malformed label width stays unresolved", () => {
  const mark = (value, around) => composeRules.tabPlace({ rule: { tab: "position", gives: { width: "w", offset: "off" } }, read: [{ value }], around, like });
  const args = { selectedTabIndex: { value: 2 }, matchContentSize: true };
  const around = (key) => { assert.equal(key, "position@tab-3"); return { left: 4, width: 40, contentWidth: 17 }; };
  assert.equal(mark(args, around).gives[1].value.x.value, 15.5);
  for (const bad of [undefined, NaN, Infinity, -Infinity]) {
    assert.throws(() => mark({ ...args, currentTabPosition: { left: 0, width: 40, contentWidth: bad } }, assert.fail), /contentWidth is not one number/);
    assert.throws(() => mark({ selectedTabIndex: bad }, assert.fail), /selectedTabIndex is not one number/);
  }
});

test("the second toolbar point is measured only when the primary anchor cannot fit", () => {
  const rule = { area: "area", toolbar: "toolbar", gives: "at", at: "anchor" };
  const around = (key) => key === "area" ? { width: 300, height: 80 } : { width: 80, height: 20 };
  const menu = (y, second) => toolbarRules.selectionToolbar({
    rule, like, around, given: (key) => ({ anchorAbove: { dx: 120, dy: y }, anchorBelow: second })[key],
  });
  assert.equal(menu(20, { get dx() { return assert.fail("unused point"); } }).gives[1].value, 0);
  assert.throws(() => menu(19, undefined), /do not include the point below the selection/);
  for (const bad of [NaN, Infinity, -Infinity]) {
    assert.throws(() => menu(19, { x: bad, y: 40 }), /below the selection is not one number/);
  }
  assert.equal(menu(19, { x: 298, y: 43 }).gives[0].value, 220);
});

test("density conversion distinguishes a zero line, signed zero scale and invalid observations", () => {
  const rule = { lines: ["stroke"], density: "density", shares: { Super: 0.5 }, ascent: "ascent" };
  const hair = (scale) => composeChoices.hairline({ rule, path: "stroke", around: () => scale }).value;
  const shift = (scale) => composeChoices.shiftOfAscent({ rule, name: "Super", args: {}, around: (k) => k === "ascent" ? 7.5 : scale }).value;
  assert.equal(composeChoices.hairline({ rule, path: "other", around: assert.fail }).value, 0);
  assert.equal(hair(0), Infinity);
  assert.equal(hair(-0), -Infinity);
  assert.ok(Number.isNaN(shift(0)));
  assert.equal(shift(2), 3.5);
  for (const bad of [undefined, NaN, Infinity, -Infinity, "2"]) {
    assert.throws(() => hair(bad), /density is not one number/);
    assert.throws(() => shift(bad), /density is not one number/);
  }
});

test("a physical inset needs a scale and yields to an explicit logical inset", () => {
  const from = { file: "view.dart" };
  const top = flutter("widgets.SafeArea.top", true, from);
  const logical = flutter("widgets.MediaQueryData.padding", { top: 7 });
  const convert = (value, scale, more = []) => withSurroundings([top], [
    ...more, flutter("dart:ui.FlutterView.padding", { top: value }), flutter("widgets.MediaQueryData.devicePixelRatio", scale),
  ])[0];
  const row = convert(72, 3);
  assert.equal(row.from, from);
  assert.equal(row.value.top.value, 24);
  assert.equal(convert(Infinity, 3, [logical]).value.top.value, 7);
  for (const scale of [undefined, NaN, 0, -0]) assert.match(convert(72, scale).problem, /do not include widgets.MediaQueryData.padding/);
  for (const bad of [Infinity, -Infinity, NaN]) assert.match(convert(bad, 3).problem, /not four lengths/);
  assert.equal(convert("bad", 3).problem, "measurement is not one number");
});

test("window orientation suppresses conflicting ratios and ratio arithmetic keeps exceptional results", () => {
  const bounds = (min, max, ...extras) => withSurroundings([
    android("minAspectRatio", min), android("maxAspectRatio", max), ...extras,
  ], [screen(400, 800)]).map(({ value }) => value);
  assert.deepEqual(bounds("2", "1.5"), [300, 600]);
  assert.deepEqual(bounds(2, 1.5, android("screenOrientation", undefined)), []);
  assert.deepEqual(bounds(2, 1.5, android("screenOrientation", "reverseLANDSCAPE")), [400, 200]);
  assert.deepEqual(bounds(Infinity, NaN), [0, 800]);
  assert.deepEqual(bounds(undefined, -Infinity), [400, -Infinity]);
  assert.deepEqual(bounds(NaN, Infinity), [400, 800]);
});

test("grid counts preserve exceptional division and reject invalid selected measurements", () => {
  const rule = { name: "GridCells", sizes: { Adaptive: "minSize", FixedSize: "size" }, room: { width: "w", height: "h" } };
  const grid = (room, size, name = "Adaptive") => composeChoices.cells({
    rule, args: { size, minSize: size }, name,
    fact: { value: { columns: { api: "GridCells." + name }, "contentPadding.top": NaN } },
    around: (key) => { assert.equal(key, "w"); return room; },
  });
  assert.equal(grid(10, 0).count, Infinity);
  assert.ok(Number.isNaN(grid(0, 0).count));
  assert.throws(() => grid(10, 0, "FixedSize"), RangeError);
  assert.deepEqual(grid(12, 20, "FixedSize"), { cells: "Sizes", sizes: [{ value: 12, unit: "dp" }] });
  for (const bad of [undefined, NaN, Infinity, -Infinity]) {
    assert.throws(() => grid(bad, 30), /w is not one number/);
    assert.throws(() => grid(60, bad), /minSize is not one number/);
  }
});

test("window, layout, popup and inset failures name the selected measurement", () => {
  const width = (enabled, around) => composeRules.windowWidth({ rule: { widest: "preferred", on: "window", gives: "size" }, given: () => enabled, around, like });
  assert.deepEqual(width(false, assert.fail), {});
  assert.deepEqual(width(true, () => 0).gives, [{ path: "size", on: "window", value: { max: { value: 0, unit: "dp" } } }]);
  for (const bad of [undefined, NaN, Infinity, -Infinity]) {
    assert.throws(() => width(true, () => bad), /preferred is not one number/);
    const read = [{ path: "layout", value: { result: { width: 10, height: 20, x: 4, y: bad } } }];
    assert.throws(() => composeRules.layoutResult({ read, rule: {}, like }), /do not include the size and the place/);
    assert.throws(() => composeRules.popupPlace({ read, rule: {}, around: assert.fail, like }), /y is not one number/);
    const insets = (left, right) => composeChoices.insets({ rule: { of: ["system"], edges: ["start"], direction: "dir" }, around: (key) => key === "dir" ? "rtl" : { left, right } });
    assert.deepEqual(insets(bad, 9), { right: { value: 9, unit: "dp" } });
    if (bad === undefined) assert.equal(insets(2, bad).right.value, 0);
    else assert.throws(() => insets(2, bad), /an inset is not one number/);
  }
});

test("constraint settings retain the winning argument, provenance and unknown facts", () => {
  const from = { text: "source constraint", location: { file: "view.swift" } };
  const pin = (id) => ({ platform: "iOS", path: "UIKit.NSLayoutAnchor.constraint(equalTo:constant:)", id, value: { c: { value: 2, unit: "dp" } }, from });
  const set = (of, value) => ({ platform: "iOS", path: "UIKit.NSLayoutConstraint.constant", of, value });
  const opaque = { value: 7, unit: "pt", record: undefined };
  const unmade = set("absent", 4);
  const unknown = { ...set("gap", 8), path: "UIKit.NSLayoutConstraint.notASetter" };
  const missing = set("undefined", 42);
  const input = {
    facts: [pin("gap"), pin("other"), pin(undefined), set("gap", 5), unmade, unknown, missing],
    slots: { controls: [{ facts: [set("other", opaque)] }] },
  };
  const { facts, slots } = withOwnConstraints(input);
  assert.deepEqual(facts[0].value.c, { value: 5, unit: "dp" });
  assert.equal(facts[0].from, from);
  assert.equal(facts[1].value.c, opaque);
  assert.deepEqual(facts[2].value.c, { value: 2, unit: "dp" });
  assert.deepEqual(facts.slice(3), [unmade, unknown, missing]);
  assert.deepEqual(slots.controls[0].facts, []);
  assert.equal(input.facts[0].value.c.value, 2);
  assert.equal(input.slots.controls[0].facts.length, 1);
});

test("model names leave unrelated declarations alone and record one reason per incomplete rule", () => {
  const from = { text: "anchor", line: 2 };
  const rule = (value, property = "edgeConstraint") => ({ property, value: { kind: "keyword", value }, from });
  const [ok, missing, other] = [rule("#title.top = #bar.bottom"), rule("#missing.start = #nope.end"), rule("#title", "color")];
  const element = { style: [ok, missing, other], unresolvedStyle: [{ reason: "earlier" }] };
  withModelNames([element], new Map([["title", "page.0"], ["bar", "page.1"]]));
  assert.equal(ok.value.value, "#page.0.top = #page.1.bottom");
  assert.equal(ok.from, from);
  assert.equal(other.value.value, "#title");
  assert.equal(missing.value.kind, "unresolved");
  assert.match(missing.value.reason, /missing and nope/);
  assert.deepEqual(element.unresolvedStyle, [{ reason: "earlier" }, { ...from, reason: missing.value.reason }]);
});
