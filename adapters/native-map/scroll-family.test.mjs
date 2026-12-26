// Exercise the public tree and motion callers, including what stays in
// JavaScript when a conversion uses an opaque SDK object more than once.
import assert from "node:assert/strict";
import test from "node:test";
import { convertMotion } from "../../scripts/platforms/convert-motion.mjs";
import { controlTree } from "./controls.mjs";
import { Missing } from "./missing-fact.mjs";
import { scrollToMotion } from "./motion-scroll-places.mjs";
import { scrolled as phases } from "./motion-scrolls.mjs";
import { scrolled } from "./scroll-position.mjs";
import { scrollViewActions } from "./scroll-views.mjs";

const rule = { scrollers: { down: "v", across: "h", hides: "auto", frame: "frame", document: "doc", knobStyle: "ink" } };
const child = { type: "document", read: () => 42 };
const ink = { value: Symbol("knob") };
function layout(size, overrides, style = ".legacy") {
  const found = { children: [child] };
  const given = { v: true, h: true, auto: true, frame: [8, 9, 200, 120], doc: { arguments: { frame: size } }, ink, ...overrides };
  const accepted = scrollViewActions.scrollers(found, style, { rule, given });
  const nodes = [];
  function visit(node) {
    nodes.push(node);
    node.children?.forEach(visit);
  }
  visit(found.children[0]);
  assert.ok(nodes.includes(child));
  const bars = nodes.filter((node) => node.type === "AppKit.NSScroller").map((node) => node.arguments);
  for (const bar of bars) assert.equal(bar.knobStyle, ink);
  const corner = nodes.find((node) => node.type === "corner");
  assert.deepEqual(corner?.declares, bars.length === 2 ? [["width", 17]] : undefined);
  return { accepted, bars, shares: bars.map((bar) => bar.knobProportion) };
}

test("each automatic scroller can force the other exactly past its remaining room", () => {
  assert.deepEqual(layout([201, 104]).shares, [103 / 104, 183 / 201]);
  assert.deepEqual(layout([201, 103]).shares, [200 / 201]);
  assert.deepEqual(layout([201, 104], { h: undefined }).shares, []);
  assert.deepEqual(layout([201, 104], { v: undefined }).shares, [200 / 201]);
  assert.deepEqual(layout([184, 121]).shares, [103 / 121, 183 / 184]);
  assert.deepEqual(layout([183, 121]).shares, [120 / 121]);
  assert.deepEqual(layout([184, 121], { v: undefined }).shares, []);
  assert.deepEqual(layout([184, 121], { h: undefined }).shares, [120 / 121]);
  assert.deepEqual(layout({ width: 200, height: 120 }).shares, []);
  assert.deepEqual(layout([90, 60], { auto: undefined }).bars.map((bar) => bar.isEnabled), [false, false]);
  assert.equal(layout([220, 130], { auto: "false" }).accepted, false);
  assert.throws(() => layout(undefined), /size of the document/);
  assert.throws(() => layout([100, 100], { frame: [NaN, 120] }), Missing);
  assert.deepEqual(layout(undefined, {}, ".overlay").bars, []);
  assert.equal(layout(undefined, {}, ".unknown").accepted, false);
});

test("the AppKit caller keeps the track extents and the knob override on the right controls", () => {
  const bars = (options) => {
    const args = {
      frame: [200, 120], documentView: { type: "AppKit.NSView", arguments: { frame: [184, 121] } },
      hasVerticalScroller: true, hasHorizontalScroller: true, autohidesScrollers: true,
      scrollerStyle: ".legacy", scrollerKnobStyle: ".light", ...options,
    };
    const location = { file: "List.swift", line: 2, column: 1 };
    const root = controlTree({ platform: "macos", location, type: "AppKit.NSScrollView", arguments: args }, () => ({}));
    const result = [];
    function visit(node) {
      if (node.control?.kind === "scrollbar") result.push(node.control.numbers);
      node.children?.forEach(visit);
    }
    visit(root);
    return result;
  };
  assert.deepEqual(bars(), [
    { extent: 103 / 121, value: 0, "light-knob": 1 },
    { extent: 183 / 184, value: 0, "light-knob": 1, across: 1 },
  ]);
  assert.deepEqual(bars({ hasVerticalScroller: false }), []);
  assert.deepEqual(bars({ hasHorizontalScroller: false }), [{ extent: 120 / 121, value: 0, "light-knob": 1 }]);
  assert.deepEqual(bars({ scrollerStyle: ".overlay" }), []);
});

test("indicator defaults, overrides, unrepresentable pairs and extra keys are distinct", () => {
  const found = { style: [] };
  const run = (args) => scrollViewActions.indicators(found, { arguments: args }, { rule: { indicators: ["v", "h"] } });
  run({});
  run({ v: false, h: false });
  assert.throws(() => run({ h: false }), Missing);
  assert.equal(run({ h: 0 }), false);
  assert.equal(run({ extra: undefined }), false);
  assert.deepEqual(found.style, [["scrollbarWidth", "auto"], ["scrollbarWidth", "none"]]);
});

test("a position ID wins over a direct ID and only its modifier sets the anchor", () => {
  const rule = {
    position: "position", id: "selected", anchor: "align", named: "id", inside: ["nested"], says: "position",
    anchors: { top: "start center" }, reveal: { initialScrollTarget: "into-view" },
  };
  const id = {};
  id.self = id;
  const row = (id) => ({ type: "row", arguments: { id } });
  const children = [row(2), { type: "nested", children: [row(id)] }, row(id), row(id)];
  const position = { arguments: { id, anchor: ".bottom" } };
  const run = (more) => scrolled({ arguments: { selected: 2, position, ...more }, children }, rule);
  const aligned = run({ align: ".top" });
  assert.deepEqual(aligned.children.map((c) => c.declares), [undefined, undefined, [["initialScrollTarget", "nearest"], ["scrollSnapAlign", "start center"]], undefined]);
  assert.equal(aligned.children[2].arguments.id, id);
  assert.equal(aligned.children[3], children[3]);
  assert.deepEqual(run().children[2].declares, [["initialScrollTarget", "into-view"]]);
  assert.deepEqual(run({ position: undefined }).children[0].declares, [["initialScrollTarget", "into-view"]]);
  assert.deepEqual(run({ align: ".invalid" }).unread, ["position"]);
  assert.deepEqual(run({ align: NaN }).unread, ["position"]);
  assert.deepEqual(run({ position: { arguments: { id: {} } } }).unread, ["position"]);
  assert.deepEqual(scrolled({ children }, rule), { children });
});

test("an edge, a point and an empty position have distinct effects", () => {
  const rule = { position: "place", edges: { trailing: "end start" }, says: "place" };
  const run = (args) => scrolled({ arguments: { place: { arguments: args } } }, rule);
  assert.deepEqual(run({ edge: ".trailing", y: 3 }).declares, [["initialScrollPosition", "end start"]]);
  assert.deepEqual(run({ point: { x: 7 }, y: 3 }).declares, [["initialScrollOffsetX", { kind: "length", value: 7, unit: "px" }]]);
  assert.deepEqual(run({ y: 3 }).declares, [["initialScrollOffsetY", { kind: "length", value: 3, unit: "px" }]]);
  assert.deepEqual(run({ idType: "Int" }), { arguments: {} });
  assert.deepEqual(run({ edge: ".unknown" }).unread, ["place"]);
});

test("the last inset applies to a held offset and no partial position survives a bad axis", () => {
  const rule = { offset: "offset", holder: "config", inset: "inset", says: "offset" };
  const facts = [10, 12].map((value) => ({ path: "view.inset", value: { top: { value } } }));
  const run = (offset) => scrolled({ facts, arguments: { offset: { y: 8 }, config: { arguments: { offset, other: child } } } }, rule);
  const held = run({ arguments: { _: { x: 3, y: -12 } } });
  assert.equal(held.arguments.config.arguments.other, child);
  assert.deepEqual(held.declares.map(([key, { value }]) => [key, value]), [["initialScrollOffsetX", 3], ["initialScrollOffsetY", 0]]);
  assert.equal(run(undefined).declares[0][1].value, 20);
  const invalidInset = scrolled({ facts: [{ path: "view.inset", value: { top: NaN } }], arguments: { offset: { y: 8 } } }, rule);
  assert.deepEqual(invalidInset.unread, ["offset"]);
  for (const y of [-13, NaN, "2"]) {
    const bad = run({ x: 3, y });
    assert.deepEqual(bad.unread, ["offset"]);
    assert.equal(bad.declares, undefined);
  }
});

const from = { syntax: "call", text: "sample", location: { file: "List.swift", line: 1, column: 1, start: 0, end: 6 } };
const convert = (...facts) => convertMotion(facts.map((fact) => ({ platform: "iOS", from, ...fact })), { target: "card" });
const move = { motion: "scrollTo", axis: "horizontal", offset: 40, viewport: 80, content: 240, target: { start: 120, size: 20 } };

test("the scroll caller keeps track ownership and reports missing facts independently", () => {
  const anchored = { ...move, arguments: { scrollTargetAnchor: { arguments: { x: 0.25 } } } };
  const result = convert(move, { ...move, content: undefined }, anchored, { ...move, target: { size: 10 } }, { ...move, target: undefined });
  assert.deepEqual(result.animations.map(({ tracks: [track] }) => track.keyframes[1].value.operations[0].translate.x.value), [-20, -65, 0]);
  assert.deepEqual(result.unresolved, Array(2).fill({ ...from, reason: "The place and size of what scrolls are not known" }));
  const trigger = { kind: "gesture" };
  const timing = { durationMs: 120 };
  const [run] = scrollToMotion({ ...move, trigger }, timing);
  assert.equal(run.trigger, trigger);
  assert.equal(run.timing, timing);
  assert.throws(() => scrollToMotion({ ...move, axis: "wrong" }), /not known: axis/);
  assert.throws(() => scrollToMotion({ ...move, arguments: { scrollTargetAnchor: { y: 1 } } }), /point is not known/);
});

test("the view timeline preserves repeated phase identity and explicit omissions", () => {
  const values = { identity: child, topLeading: Symbol(), bottomTrailing: Symbol() };
  const transition = (args) => phases({ platform: "iOS", values, configuration: { type: "interactive", arguments: args }, size: 100, viewport: 300 });
  const entry = transition({ threshold: { type: "inset", arguments: { self: "hidden", by: 30 } }, timingCurve: "linear" });
  assert.deepEqual(entry.frames.map((frame) => frame.offset), [0, 0.075, 0.925, 1]);
  assert.ok(entry.frames.every((frame) => !("easing" in frame)));
  assert.equal(entry.frames[1].value, child);
  assert.equal(entry.frames[2].value, child);
  assert.equal(transition({}).frames[1].offset, 0.25);
  assert.deepEqual(transition({ threshold: "hidden", timingCurve: "bad" }).frames.map((frame) => frame.value), [values.bottomTrailing, values.bottomTrailing]);
  assert.throws(() => transition({ threshold: undefined }), /threshold is not known/);
  assert.throws(() => transition({ threshold: { type: "visible", arguments: { amount: undefined } } }), /threshold is not known/);
  assert.throws(() => transition({ threshold: { type: "inset", arguments: { self: "hidden" } } }), /inset/);
  assert.throws(() => transition({ timingCurve: undefined }), /curve is not known/);
});

test("a nested visual suppression wins before missing impact and API diagnostics", () => {
  const widget = { platform: "Compose", motion: "widget", type: "overscroll" };
  const wrap = (value) => ({ type: "withoutEventHandling", arguments: { overscrollEffect: value } });
  const run = (overscrollEffect) => convert({ ...widget, arguments: { overscrollEffect } });
  assert.deepEqual(run(wrap({ type: "withoutVisualEffect" })).unresolved, []);
  assert.deepEqual(run(wrap(null)).animations, []);
  assert.match(run(wrap(undefined)).unresolved[0].reason, /which one runs/);
  assert.match(run(wrap({ type: "unrecognized" })).unresolved[0].reason, /application builds/);
});
