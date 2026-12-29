import assert from "node:assert/strict";
import test from "node:test";
import { nativeMotion } from "./motion-facts.mts";
import { ruleOf, widgetPlan } from "./motion-table.mts";
import { zoomEffects } from "./motion-outlines.mts";

const rule = ruleOf("ios", "transitions", "NavigationTransition.zoom");
const values = {
  dimmingColor: "#ff440040",
  dimmingVisualEffect: { type: "UIBlurEffect", arguments: { style: "regular" } },
};
const node = { opaque: Symbol() };
node.self = node;
const context = {
  origin: [0.4, 0.1], size: { width: 390, height: 844 }, colorScheme: "dark",
  source: { node, x: 12, y: 25, width: 34, height: 55, cornerRadius: 8 },
};

test("both zoom contents share retained samples and keep the source view on the host", () => {
  for (const [phase, count] of [["enter", 18], ["exit", 91]]) {
    const effects = zoomEffects(rule, values, phase, context);
    const [shade, material, ground, copy, screen] = effects;
    assert.equal(copy.part.copyOf, node);
    assert.ok(effects.every((effect) => effect.timing === screen.timing));
    const offsets = screen.tracks[0].keyframes.map((frame) => frame.offset);
    assert.equal(offsets.length, count);
    assert.equal(offsets[0], 0);
    assert.equal(offsets.at(-1), 1);
    for (const track of [...copy.tracks.slice(0, 2), ...screen.tracks.slice(0, 2)])
      assert.deepEqual(track.keyframes.slice(0, count).map((frame) => frame.offset), offsets);
    for (const layer of [shade, material, ground]) {
      const frames = layer.tracks.find((track) => track.property === "background").keyframes;
      assert.equal(frames.at(-1).offset, 1);
      assert.ok(frames.at(-1).value.value.endsWith("00"));
    }
  }
});

test("zoom failures report missing geometry before unreadable materials", () => {
  const zoom = (source) => zoomEffects(rule, {}, "enter", { ...context, source });
  assert.throws(() => zoom({}), /element that the screen grows from/);
  assert.throws(() => zoom(context.source), /not known: shade/);
  assert.throws(() => zoomEffects(rule, values, "enter", { ...context, colorScheme: undefined }), /colorScheme/);
});

const effect = (type, args, children) => ({
  from: { text: type, location: { line: 1 } }, trigger: { kind: "load" },
  platform: "Android", motion: "effect", type, arguments: args, children,
  size: { width: 40, height: 60 },
});
const alpha = effect("alpha", { duration: 140, fromAlpha: 0, toAlpha: 1 });

test("nested sets add delays, overwrite child duration and preserve explicit false fill", () => {
  const extend = effect("extend", { fromExtendRight: "25%", toExtendBottom: "-5px" });
  const inner = effect("set", { startOffset: 10 }, [alpha, extend]);
  const outer = effect("set", { startOffset: 40, duration: 125, fillAfter: false }, [inner]);
  const { animations, unresolved } = nativeMotion([outer], { target: "screen" });
  assert.deepEqual(unresolved, []);
  assert.equal(animations.length, 2);
  for (const { timing, location } of animations) {
    assert.equal(timing.delayMs, 50);
    assert.equal(timing.durationMs, 125);
    assert.equal(timing.fill, "backwards");
    assert.equal(location, outer.from.location);
  }
  const [start, end] = animations[1].tracks[0].keyframes;
  assert.deepEqual(start.value.operations[0].right, { value: 10, unit: "px" });
  assert.deepEqual(end.value.operations[0].bottom, { value: 0, unit: "px" });
});

test("one bad child rejects its set without losing the next motion", () => {
  const set = effect("set", { duration: 90 }, [alpha, effect("scale", { pivotX: "7dp" })]);
  const { animations, unresolved } = nativeMotion([set, alpha], { target: "screen" });
  assert.equal(animations.length, 1);
  assert.equal(animations[0].location, alpha.from.location);
  assert.deepEqual(unresolved, [{ ...set.from, reason: "A motion value is not known: fromXScale" }]);
});

test("widget bindings keep opaque handles and distinguish a missing timing from an override", () => {
  const widget = { platform: "Compose", type: "AnimatedContent" };
  const plan = (args) => widgetPlan({ ...widget, arguments: args }).values;
  assert.equal(plan({}).sizeAnimationSpec.type, "AnimatedContentDefaults.SizeAnimationSpec");
  for (const value of [undefined, null, node, () => 42]) {
    const values = plan({ sizeAnimationSpec: value });
    assert.ok(Object.hasOwn(values, "sizeAnimationSpec"));
    assert.equal(values.sizeAnimationSpec, value);
  }
});

test("indeterminate zoom scale fails before shade resolution", () => {
  const size = { ...context.size, width: 0 };
  const source = { ...context.source, width: 0 };
  assert.throws(() => zoomEffects(rule, {}, "enter", { ...context, size, source }), /finite numbers/);
});

test("an invalid edge fraction and an array length preserve their numeric observations", () => {
  const extend = effect("extend", { duration: 12, fromExtendBottom: {}, toExtendTop: [1] });
  const { animations } = nativeMotion([extend], { target: "screen" });
  const [start, end] = animations[0].tracks[0].keyframes;
  assert.ok(Number.isNaN(start.value.operations[0].bottom.value));
  assert.equal(end.value.operations[0].top.value, 1);
});
