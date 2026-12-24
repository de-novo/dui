// Motion inputs of the platforms as animations of the model. Curves and springs are checked
// at several times by crates/dui-core/tests/native_motion.rs with the same fixture.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { complexOf } from "../../adapters/native-map/android-complex.mjs";
import { timingOf } from "../../adapters/native-map/motion-timing.mjs";
import { convertMotion } from "./convert-motion.mjs";
import { verdictOf } from "./motion-verdicts.mjs";

const read = (path) => JSON.parse(readFileSync(new URL("../../" + path, import.meta.url), "utf8"));
const table = read("rules/input/motion.v1.json");

const from = { syntax: "modifier", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
const call = (type, given = {}) => ({ type, arguments: given });
const percent = (value) => ({ value, unit: "percent" });
const px = (value) => ({ value, unit: "px" });

const motion = (fact, options) => convertMotion([{ from, ...fact }], { target: "card", ...options });
function animations(fact, options) {
  const { animations: found, unresolved } = motion(fact, options);
  assert.deepEqual(unresolved, []);
  return found;
}
function reason(fact, options) {
  const { animations: found, unresolved } = motion(fact, options);
  assert.deepEqual(found, []);
  return unresolved[0].reason;
}
// The values of a track by offset.
const values = ({ keyframes }) => keyframes.map(({ offset, value }) => [offset, value?.value ?? value?.operations]);

const close = (actual, expected, path = "") => {
  if (typeof expected === "number") return assert.ok(Math.abs(actual - expected) <= 1e-6 * Math.max(1, Math.abs(expected)), `${path}: ${actual}, not ${expected}`);
  if (expected === null || typeof expected !== "object") return assert.equal(actual, expected, path);
  assert.deepEqual(Object.keys(actual).sort(), Object.keys(expected).sort(), path);
  for (const [key, value] of Object.entries(expected)) close(actual[key], value, path + "/" + key);
};

test("each spec has the timing the sampler is checked with", () => {
  for (const { name, platform, spec, timing } of read("fixtures/native-motion/timings.json")) {
    const actual = { ...timingOf(platform, spec).timing };
    delete actual.fill;
    close(actual, timing, name);
  }
});

test("each fact has the animations the sampler is checked with", () => {
  const rows = ["frames", "shared"].flatMap((file) => read(`fixtures/native-motion/${file}.json`));
  // The boxes of one screen, each with facts of its own.
  for (const { name, platform, facts, animations: expected } of read("fixtures/native-motion/lookahead.json")) {
    const converted = Object.entries(facts).map(([target, own]) => convertMotion(own.map((fact) => ({ from, platform, ...fact })), { target }));
    assert.deepEqual(converted.flatMap(({ unresolved }) => unresolved), [], name);
    close(converted.flatMap(({ animations }) => animations), expected, name);
  }
  for (const { name, platform, facts, animations: expected, parts: added = [], options } of rows) {
    const { animations: actual, parts, unresolved } = convertMotion(facts.map((fact) => ({ from, platform, ...fact })), { target: "card", ...options });
    assert.deepEqual(unresolved, [], name);
    close(actual, expected, name);
    close(parts, added, name);
  }
});

test("every curve and timing of the table converts or names a gap", () => {
  const { gaps, platforms } = table;
  const walk = (value) => {
    if (!value || typeof value !== "object") return;
    if (typeof value.open === "string") assert.ok(gaps[value.open], value.open);
    Object.values(value).forEach(walk);
  };
  walk(platforms);
  for (const { sources } of Object.values(platforms)) for (const url of Object.values(sources ?? {})) assert.match(url, /^https:/);
});

test("the verdict of an input follows the table, and the rest is listed with a reason", () => {
  assert.equal(verdictOf("Compose", "androidx.compose.animation.EnterExitTransitionKt.fadeIn").verdict, "converted");
  assert.deepEqual(verdictOf("Compose", "androidx.compose.animation.EnterExitTransitionKt.scaleIn-L8ZKh-E$default"), { verdict: "same-as", where: "androidx.compose.animation.EnterExitTransitionKt.scaleIn", note: "the same function under its compiled name" });
  assert.deepEqual(verdictOf("Compose", "androidx.compose.animation.core.EasingFunctionsKt.EaseInBounce"), { verdict: "converted", where: "`easing`", note: "" });
  assert.equal(verdictOf("Compose", "androidx.compose.animation.unveilIn").verdict, "converted");
  assert.equal(verdictOf("iOS", "UIKit.UIGravityBehavior.init(items:)").verdict, "converted");
  assert.equal(verdictOf("iOS", "UIKit.UISnapBehavior.damping").verdict, "converted");
  assert.equal(verdictOf("Android", "R.attr.windowEnterAnimation").verdict, "converted");
  assert.equal(verdictOf("Android", "R.attr.windowEnterTransition").verdict, "converted");
  assert.equal(verdictOf("Android", "R.attr.windowSharedElementEnterTransition").verdict, "converted");
  assert.equal(verdictOf("Android", "R.attr.reparentWithOverlay").verdict, "converted");
  assert.equal(verdictOf("Android", "R.attr.fadeDuration").verdict, "needs-context");
  assert.equal(verdictOf("Flutter", "material.Nothing.known"), undefined);
  const { platforms } = read("rules/input/motion-inputs.v1.json");
  for (const rule of Object.values(platforms).flat()) {
    assert.ok(["converted", "same-as", "needs-context", "open", "not-visual"].includes(rule.verdict));
    assert.ok(rule.verdict === "converted" || rule.verdict === "same-as" ? rule.where : rule.note, rule.inputs[0]);
  }
});

test("an implicit animation declares how its values change", () => {
  const [fade] = animations({ platform: "Flutter", motion: "widget", type: "AnimatedOpacity", inputs: ["opacity"], arguments: { duration: 200, curve: "Curves.easeIn" } });
  assert.deepEqual(fade.trigger, { kind: "change" });
  assert.deepEqual(fade.tracks, [{ property: "opacity" }]);
  assert.equal(fade.timing.durationMs, 200);
  assert.equal(fade.timing.fill, "both");
  const [layer] = animations({ platform: "iOS", motion: "change", inputs: ["UIKit.UIView.alpha", "UIKit.UIView.backgroundColor"], spec: call("UIView.animate", { withDuration: 0.3 }) });
  assert.deepEqual(layer.tracks, [{ property: "opacity" }, { property: "background" }]);
});

test("keyframes keep their times, values and curves", () => {
  // keyframes { durationMillis = 400; 0.2f at 100 using LinearEasing; 0.8f at 200 }
  const spec = call("keyframes", { durationMillis: 400, at: [{ value: 0.2, at: 100, using: "FastOutSlowInEasing" }, { value: 0.8, at: 200 }] });
  const [{ tracks }] = animations({ platform: "Compose", motion: "animate", input: "alpha", values: { from: 0, to: 1 }, spec });
  assert.deepEqual(values(tracks[0]), [[0, 0], [0.25, 0.2], [0.5, 0.8], [1, 1]]);
  assert.deepEqual(tracks[0].keyframes[1].easing, { kind: "cubicBezier", points: [0.4, 0, 0.2, 1] });
  // CAKeyframeAnimation spreads values without times evenly, and a discrete one holds each.
  const layer = (given) => animations({ platform: "iOS", motion: "animate", input: "opacity", spec: call("CAKeyframeAnimation", { duration: 1, ...given }) })[0];
  assert.deepEqual(values(layer({ values: [0, 1, 0.5] }).tracks[0]), [[0, 0], [0.5, 1], [1, 0.5]]);
  const held = layer({ values: [0, 1], calculationMode: "discrete" }).tracks[0];
  assert.deepEqual(values(held), [[0, 0], [0.5, 1], [1, 1]]);
  assert.equal(held.keyframes[0].easing.kind, "steps");
  // UIKit's keyframes start from the value before them.
  const spans = call("UIView.animateKeyframes", { withDuration: 1, keyframes: [{ relativeStartTime: 0, relativeDuration: 0.5, value: 0.2 }, { relativeStartTime: 0.75, relativeDuration: 0.25, value: 1 }] });
  const [{ tracks: span }] = animations({ platform: "iOS", motion: "animate", input: "alpha", spec: spans });
  assert.deepEqual(values(span[0]), [[0, undefined], [0.5, 0.2], [0.75, 0.2], [1, 1]]);
  // SwiftUI keyframes say how long each takes.
  const track = call("KeyframeTrack", { keyframes: [call("LinearKeyframe", { to: 1, duration: 0.3 }), call("MoveKeyframe", { to: 0.5 }), call("LinearKeyframe", { to: 0, duration: 0.1 })] });
  const [linear] = animations({ platform: "iOS", motion: "animate", input: "opacity", values: { from: 0 }, spec: track });
  assert.deepEqual(values(linear.tracks[0]), [[0, 0], [0.75, 1], [0.75, 0.5], [1, 0]]);
  assert.equal(linear.timing.durationMs, 400);
});

test("one axis of a transform moves beside the others", () => {
  const animate = (input, more) => animations({ platform: "Compose", motion: "animate", input, values: { from: 0, to: 10 }, unit: "px", spec: call("tween"), ...more })[0].tracks[0];
  const x = animate("translationX");
  assert.equal(x.part, "translate");
  assert.deepEqual(values(x), [[0, [{ translate: { x: px(0), y: px(0) } }]], [1, [{ translate: { x: px(10), y: px(0) } }]]]);
  assert.equal(x.keyframes[0].composition, "accumulate");
  assert.deepEqual(values(animate("scaleY", { values: { from: 1, to: 2 } }))[1], [1, [{ scale: { x: 1, y: 2 } }]]);
  const turn = { platform: "iOS", motion: "animate", input: "transform.rotation.z", values: { from: 0, to: Math.PI }, spec: call("CAMediaTiming", { duration: 1 }) };
  assert.deepEqual(values(animations(turn)[0].tracks[0])[1], [1, [{ rotate: { degrees: 180 } }]]);
  assert.equal(reason(turn, { ownTransform: true }), table.gaps.mixedTransform + ": transform.rotation.z");
});

test("Compose transitions start and end where the reference says", () => {
  const transition = (value, options) => animations({ platform: "Compose", motion: "transition", transition: value }, options);
  const [fade] = transition(call("fadeIn"));
  assert.deepEqual(fade.trigger, { kind: "presence", phase: "enter" });
  assert.equal(fade.timing.easing.stiffness, 400);
  assert.deepEqual(values(fade.tracks[0]), [[0, 0], [1, undefined]]);
  const [slide] = transition(call("slideInHorizontally", { animationSpec: call("tween") }));
  assert.deepEqual(values(slide.tracks[0])[0], [0, [{ translate: { x: percent(-50), y: px(0) } }]]);
  const [grow] = transition(call("expandVertically"));
  assert.deepEqual(grow.geometry, { changes: "size", from: { width: 1, height: 0 }, anchor: { x: 0.5, y: 1 }, clip: true });
  const [wide] = transition(call("shrinkHorizontally", { shrinkTowards: "Start" }), { direction: "rtl" });
  assert.deepEqual(wide.geometry, { changes: "size", to: { width: 0, height: 1 }, anchor: { x: 1, y: 0.5 }, clip: true });
  // A scale around a corner also moves the node: half its size at scale 0.
  const [corner] = transition(call("scaleIn", { transformOrigin: { pivotFractionX: 0, pivotFractionY: 1 } }));
  assert.deepEqual(values(corner.tracks[1])[0], [0, [{ translate: { x: percent(-50), y: percent(50) } }]]);
  assert.equal(transition(call("plus", { transitions: [call("fadeIn"), call("scaleIn")] })).length, 2);
  assert.equal(animations({ platform: "Compose", motion: "widget", type: "AnimatedVisibility", arguments: {} }).length, 4);
  const cross = animations({ platform: "Compose", motion: "widget", type: "Crossfade", arguments: {} });
  assert.deepEqual(cross.map(({ trigger, timing }) => [trigger.phase, timing.durationMs]), [["enter", 300], ["exit", 300]]);
});

test("SwiftUI transitions move by the node's own size", () => {
  const transition = (value, options) => animations({ platform: "iOS", motion: "transition", transition: value, spec: "default" }, options);
  const first = ({ tracks }) => tracks[0].keyframes.find(({ value }) => value).value.operations;
  const [enter, exit] = transition("slide");
  assert.deepEqual(first(enter), [{ translate: { x: percent(-100), y: percent(0) } }]);
  assert.deepEqual(first(exit), [{ translate: { x: percent(100), y: percent(0) } }]);
  assert.deepEqual(first(transition("slide", { direction: "rtl" })[0]), [{ translate: { x: percent(100), y: percent(0) } }]);
  const push = transition(call("push", { edge: ".bottom" }));
  assert.deepEqual(push.map(first), [[{ translate: { x: percent(0), y: percent(100) } }], [{ translate: { x: percent(0), y: percent(-100) } }]]);
  assert.equal(push[0].tracks[1].property, "opacity");
  const mixed = transition(call("asymmetric", { insertion: "opacity", removal: call("scale", { scale: 0.5 }) }));
  assert.deepEqual(mixed.map(({ trigger, tracks }) => [trigger.phase, tracks[0].property]), [["enter", "opacity"], ["exit", "transform"]]);
  const own = transition(call("animation", { transition: "opacity", animation: call("linear", { duration: 1 }) }));
  assert.equal(own[0].timing.durationMs, 1000);
  assert.match(reason({ platform: "iOS", motion: "transition", transition: "symbolEffect", spec: "default" }), /without a number/);
  assert.match(reason({ platform: "iOS", motion: "transition", transition: "opacity" }), /no animation of its own/);
});

test("the types of SwiftUI's transitions are their functions", () => {
  const made = (value) => animations({ platform: "macOS", motion: "transition", transition: value, spec: "default" });
  const edge = { edge: ".bottom" };
  for (const [type, name, given] of [["OpacityTransition", "opacity"], ["SlideTransition", "slide"], ["MoveTransition", "move", edge], ["PushTransition", "push", edge]])
    assert.deepEqual(made(call(type, given)), made(call(name, given)), type);
  assert.deepEqual(made(call("IdentityTransition")), []);
  const sides = { insertion: "opacity", removal: call("OffsetTransition", { offset: { width: 0, height: 10 } }) };
  assert.deepEqual(made(call("AsymmetricTransition", sides)), made(call("asymmetric", { ...sides, removal: call("offset", { y: 10 }) })));
});

test("a value function makes a transform", () => {
  const moved = (input) => ({ platform: "iOS", motion: "animate", input, values: { from: 0, to: 1 }, spec: call("CABasicAnimation", { duration: 1, valueFunction: "CAValueFunctionName.rotateX" }) });
  assert.deepEqual(values(animations(moved("transform"))[0].tracks[0])[1], [1, [{ rotate3d: { x: 1, y: 0, z: 0, degrees: 180 / Math.PI } }]]);
  assert.match(reason(moved("opacity")), /values of a transform only/);
});

test("a transition of the application starts and ends as its body drew it", () => {
  const combined = (...transitions) => call("combined", { transitions });
  const ends = { willAppear: combined(call("offset", { offset: [-20, 0] }), call("opacity", { opacity: 0.25 })), didDisappear: combined(call("scale", { scale: 0.5 })) };
  const found = animations({ platform: "iOS", motion: "transition", transition: call("Transition", ends), spec: "default" });
  assert.deepEqual(found.map(({ trigger, tracks }) => [trigger.phase, tracks[0].property]), [["enter", "transform"], ["enter", "opacity"], ["exit", "transform"]]);
  assert.equal(found[1].tracks[0].keyframes[0].value.value, 0.25);
  assert.match(reason({ platform: "iOS", motion: "transition", transition: call("Transition", { willAppear: "opacity" }), spec: "default" }), /not known/);
});

test("UIKit fits a spring to a duration, or keeps the length of its own", () => {
  const timing = (type, given) => timingOf("iOS", call(type, given)).timing;
  const animator = (given) => timing("UIViewPropertyAnimator", { duration: 1, ...given });
  // Read from the CASpringAnimation that UIKit of iOS 18 makes.
  close(animator({ dampingRatio: 0.5 }), { easing: { kind: "spring", mass: 1, stiffness: 161.7195025042, damping: 12.7168983052 } });
  close(animator({ timingParameters: call("UISpringTimingParameters", { dampingRatio: 0.5 }) }), animator({ dampingRatio: 0.5 }));
  close(animator({ timingParameters: call("UISpringTimingParameters", { duration: 0.5, bounce: 0.3 }) }), { easing: { kind: "spring", mass: 1, stiffness: 157.9136704174, damping: 17.592918860 } });
  close(animator({ timingParameters: call("UISpringTimingParameters") }), { easing: { kind: "spring", mass: 3, stiffness: 1000, damping: 500 } });
  const cubic = call("UICubicTimingParameters", { controlPoint1: { x: 0.1, y: 0.2 }, controlPoint2: { x: 0.3, y: 1 } });
  assert.deepEqual(animator({ timingParameters: cubic }), { durationMs: 1000, easing: { kind: "cubicBezier", points: [0.1, 0.2, 0.3, 1] } });
  // Read from SwiftUI's Spring: a ratio above 1 is taken as 1.
  close(timing("Spring", { settlingDuration: 0.5, dampingRatio: 1.5 }).easing, { kind: "spring", mass: 1, stiffness: 341.0236977, damping: 36.9336539 });
  // The way there and back is one repetition, and three of them were read from the layer.
  const inner = call("UIView.animate", { withDuration: 1 });
  assert.equal(timing("UIView.modifyAnimations", { animation: inner, withRepeatCount: 3, autoreverses: true }).iterations, 6);
  const repeat = timing("UIView.animate", { withDuration: 1, options: [".repeat", ".autoreverse", ".curveLinear"] });
  assert.deepEqual(repeat, { durationMs: 1000, iterations: "infinite", direction: "alternate" });
  assert.equal(timing("UIView.beginAnimations").durationMs, 200);
  // A `Spring` is exact by itself and moves in steps inside `spring`.
  assert.equal(timing("interpolatingSpring", { spring: "bouncy" }).easing.stepMs, undefined);
  close(timing("spring", { spring: "bouncy" }), timing("bouncy"));
});

test("the content that comes is stacked by the z-index of its transform", () => {
  const content = (given, more) => animations({ platform: "Compose", motion: "widget", type: "AnimatedContent", arguments: given, ...more });
  const orders = (all) => all.flatMap(({ trigger, tracks = [] }) => tracks.filter(({ property }) => property === "zIndex").map(({ keyframes }) => [trigger.phase, keyframes[0].value.value]));
  assert.deepEqual(orders(content({})), []);
  assert.deepEqual(orders(content({ targetContentZIndex: -1 }, { initialContentZIndex: 0 })), [["enter", -1], ["exit", 0]]);
  assert.deepEqual(orders(content({ targetContentZIndex: 2 }, { initialContentZIndex: 2 })), []);
  const { unresolved } = convertMotion([{ from, platform: "Compose", motion: "widget", type: "AnimatedContent", arguments: { targetContentZIndex: 1 } }], { target: "card" });
  assert.match(unresolved[0].reason, /`initialContentZIndex`/);
});

test("a tooltip of Material 3 fades and scales from 0.8 as it shows and hides", () => {
  const all = animations({ platform: "Compose", motion: "widget", type: "TooltipBox", arguments: { state: "state" } });
  const scales = all.filter(({ tracks }) => tracks[0].property === "transform");
  assert.deepEqual(scales.map(({ trigger }) => trigger.phase), ["enter", "exit"]);
  assert.deepEqual(scales.map(({ tracks }) => tracks[0].keyframes.map(({ value }) => value?.operations?.[0].scale.x ?? null)), [[0.8, null], [null, 0.8]]);
  assert.ok(all.some(({ tracks }) => tracks[0].property === "opacity"));
});

test("a shared element is shared unless a config of the application turns it off", () => {
  const fact = (state, more) => ({ platform: "Compose", motion: "shared", type: "sharedBounds", matched: "other", arguments: { sharedContentState: state }, ...more });
  const remembered = (config) => call("rememberSharedContentState", { key: "a", ...(config ? { config } : {}) });
  const moves = (state, more) => animations(fact(state, more)).some(({ geometry }) => geometry);
  assert.ok(moves(remembered()));
  assert.ok(moves(remembered(call("SharedContentConfig", { deferredTransitionBehavior: "DeferredTransitionBehavior.Static" }))));
  assert.ok(moves(remembered("SharedTransitionDefaults.SharedContentConfig")));
  assert.deepEqual(animations(fact(remembered(), { enabled: false })), []);
  const own = remembered(call("MySharedContentConfig"));
  assert.ok(moves(own, { enabled: true }));
  const { unresolved } = convertMotion([{ from, ...fact(own) }], { target: "card" });
  assert.match(unresolved[0].reason, /the adapter gives it as `enabled`/);
});

test("shared elements and moved items change their box", () => {
  const all = (platform, type, given, more) => animations({ platform, motion: "shared", type, arguments: given, matched: "other", ...more });
  const shared = (...given) => all(...given).find(({ geometry }) => geometry);
  const hero = shared("Flutter", "Hero", { tag: "a" });
  // An application with Material heroes bends their way; a linear one says so.
  assert.deepEqual(hero.geometry, { changes: "both", matched: "other", path: { curve: { kind: "circleArc" }, points: "facingCorners" }, keepsPlace: true });
  assert.deepEqual(shared("Flutter", "Hero", { createRectTween: "RectTween" }).geometry, { changes: "both", matched: "other", keepsPlace: true });
  assert.deepEqual([hero.timing.durationMs, hero.timing.easing.points], [300, [0.4, 0, 0.2, 1]]);
  assert.deepEqual(shared("iOS", "matchedGeometryEffect", { id: 1, properties: ".position" }, { spec: "smooth" }).geometry, { changes: "position", matched: "other" });
  assert.deepEqual(shared("iOS", "matchedGeometryEffect", { id: 1 }, { spec: "smooth" }).geometry, { changes: "both", matched: "other", keepsPlace: true });
  assert.equal(shared("Compose", "sharedElement", { boundsTransform: call("tween") }).timing.durationMs, 300);
  assert.equal(shared("Compose", "sharedElement", {}).timing.easing.stiffness, 400);
  const bounds = (given) => shared("Compose", "sharedBounds", given).geometry;
  const wide = { changes: "both", matched: "other", scaled: { fit: "width", x: 0.5, y: 0.5 }, keepsPlace: true, clipsFading: true };
  assert.deepEqual(bounds({}), wide);
  assert.deepEqual(bounds({ resizeMode: "SharedTransitionDefaults.ResizeMode" }), wide);
  const covering = call("ResizeMode.scaleToBounds", { contentScale: "ContentScale.Crop", alignment: "Alignment.TopStart" });
  assert.deepEqual(bounds({ resizeMode: covering }), { ...wide, scaled: { fit: "cover", x: 0, y: 0 }, clip: true });
  // While it moves it is painted over the screen, and there it can be cut by a shape.
  const above = (given) => all("Compose", "sharedElement", given).find(({ tracks }) => tracks?.[0].property === "topLayer");
  assert.deepEqual(above({ zIndexInOverlay: 2 }).tracks.map(({ property, keyframes }) => [property, keyframes[0].value.value]), [["topLayer", "painted"], ["zIndex", 2]]);
  assert.equal(above({}).timing.fill, undefined);
  assert.equal(above({ renderInOverlayDuringTransition: false }), undefined);
  const cut = (clipShape, more) => shared("Compose", "sharedElement", { clipInOverlayDuringTransition: call("OverlayClip", { clipShape }), ...more }).geometry;
  assert.deepEqual(cut("CircleShape").clipRadii, Array(4).fill({ value: 50, unit: "percent" }));
  assert.equal(cut("CircleShape", { renderInOverlayDuringTransition: false }).clip, undefined);
  assert.deepEqual([cut("RectangleShape").clip, cut("RectangleShape").clipRadii], [true, undefined]);
  const corners = Object.fromEntries(["topStart", "topEnd", "bottomEnd", "bottomStart"].map((name, value) => [name, { value, unit: "dp" }]));
  assert.deepEqual(cut({ shape: "RoundedCornerShape", corners }).clipRadii.map(({ value }) => value), [0, 1, 2, 3]);
  // An element in another one takes its cut, unless it has one itself.
  const nested = (given) => animations({ platform: "Compose", motion: "shared", type: "sharedElement", matched: "other", cutBy: "frame", arguments: given }).find(({ geometry }) => geometry).geometry;
  assert.deepEqual([nested({}).clipWithin, cut("CircleShape").clipWithin], ["frame", undefined]);
  assert.equal(nested({ clipInOverlayDuringTransition: call("OverlayClip", { clipShape: "CircleShape" }) }).clipWithin, undefined);
  assert.equal(nested({ renderInOverlayDuringTransition: false }).clipWithin, undefined);
  const [bar] = animations({ platform: "Compose", motion: "widget", type: "renderInSharedTransitionScopeOverlay", arguments: { zIndexInOverlay: 1 } });
  assert.deepEqual([bar.tracks.length, bar.timing.easing.stiffness], [2, 400]);
  // Within the shared elements a node can have its final place or size from the start.
  const kept = (type, given, more) => animations({ platform: "Compose", motion: "widget", type, arguments: given, ...more })[0];
  const [size, place] = ["skipToLookaheadSize", "skipToLookaheadPosition"].map((type) => kept(type, {}, { spec: call("tween") }));
  assert.deepEqual([size.geometry, size.timing.durationMs, size.timing.fill], [{ changes: "size", holds: true }, 300, undefined]);
  assert.deepEqual([place.geometry, kept("skipToLookaheadPosition", {}).timing.easing.stiffness], [{ changes: "position", holds: true }, 400]);
  assert.throws(() => kept("skipToLookaheadSize", { enabled: false }), /final place or size/);
  const bounded = (given, more) => kept("animateBounds", given, more).geometry;
  assert.deepEqual(bounded({}, { carrier: "list" }), { changes: "both", movesWith: "list" });
  assert.deepEqual(bounded({ animateMotionFrameOfReference: true }, { carrier: "list" }), { changes: "both" });
  const item = animations({ platform: "Compose", motion: "widget", type: "animateItem", arguments: {} });
  assert.deepEqual(item.map(({ trigger, geometry }) => geometry?.changes ?? trigger.phase), ["enter", "exit", "position"]);
  const [tile] = animations({ platform: "Flutter", motion: "change", box: "size", spec: call("ExpansionTile"), backwards: false });
  assert.deepEqual([tile.geometry, tile.timing.durationMs], [{ changes: "size" }, 200]);
});

test("the mark under a tab stretches on its way, unless it is as wide as the tab", () => {
  const mark = (type, given) => animations({ platform: "Flutter", motion: "widget", type, arguments: given })[0];
  const stretched = { changes: "both", path: { curve: { kind: "stretch" } } };
  const one = mark("TabBar", {});
  assert.deepEqual([one.trigger, one.geometry, one.timing.durationMs, one.timing.easing], [{ kind: "change" }, stretched, 300, { kind: "cubicBezier", points: [0.25, 0.1, 0.25, 1] }]);
  assert.deepEqual(mark("TabBar.secondary", {}).geometry, { changes: "both" });
  assert.deepEqual(mark("TabBar", { indicatorSize: "TabBarIndicatorSize.tab" }).geometry, { changes: "both" });
  assert.deepEqual(mark("TabBar.secondary", { indicatorAnimation: "TabIndicatorAnimation.elastic", animationDuration: 500 }).geometry, stretched);
  assert.deepEqual(mark("TabBar", { indicatorAnimation: "TabIndicatorAnimation.linear" }).geometry, { changes: "both" });
});

test("a veil is a node that covers the content or its parent", () => {
  const veil = (type, given) => motion({ platform: "Compose", motion: "transition", transition: call(type, given) });
  const { animations: found, parts } = veil("unveilIn", {});
  assert.deepEqual([found[0].target, parts.map(({ id, place }) => [id, place])], ["card/veil-inside", [["card/veil-inside", "inside"]]]);
  assert.deepEqual(parts[0].style.map(({ property }) => property), ["position", "top", "right", "bottom", "left"]);
  const both = veil("plus", { transitions: [call("veilOut", { targetColor: "#ff0000", matchParentSize: true }), call("fadeOut")] });
  assert.deepEqual([both.animations.map(({ target }) => target), both.parts[0].place], [["card/veil-after", "card"], "after"]);
  assert.deepEqual(values(both.animations[0].tracks[0]), [[0, "#ff000000"], [1, "#ff0000"]]);
  assert.deepEqual(motion({ platform: "Compose", motion: "transition", transition: call("fadeIn") }).parts, []);
});

test("a press grows a circle of ink under the content of a control", () => {
  const press = (type, given, more) => ({ platform: "Flutter", motion: "widget", type, arguments: { color: "#0000ff", ...given }, ...more });
  const { animations: found, parts } = motion(press("InkRipple", { containedInkWell: true, borderRadius: 8 }, { press: { at: [0, 0] } }));
  assert.deepEqual(found.map(({ trigger, target, timing }) => [trigger.kind, target, timing.durationMs]), [["gesture", "card/splash", 225], ["gesture", "card/splash", 375]]);
  const style = Object.fromEntries(parts[0].style.map(({ property, value }) => [property, value.value]));
  assert.deepEqual([parts.length, parts[0].place, style.borderRadius, style.opacity, style.background], [1, "under", 8, 0, "#0000ff"]);
  assert.deepEqual(animations(press("NoSplash", {})), []);
  assert.match(reason(press("InkRipple", { radius: 20 })), /known only in playback/);
  assert.match(reason(press("InkRipple", {}, { press: { at: [0, 0] } })), /follows from the size of the control/);
  assert.match(reason({ platform: "Flutter", motion: "widget", type: "Checkbox", arguments: { reactionColor: "#0000ff" } }), /which one runs/);
});

test("sparkling ink is a soft circle and its glitter, which fade at different times", () => {
  const press = (given, more = { press: { at: [-18, -6] } }) => ({ platform: "Flutter", motion: "widget", type: "InkSparkle", arguments: { color: "#3366cc99", ...given }, ...more });
  const { animations: found, parts } = motion(press({ borderRadius: 8 }));
  assert.deepEqual(parts.map(({ id, place }) => [id, place]), [["card/splash", "under"], ["card/splash-glitter", "under"]]);
  assert.deepEqual(found.map(({ timing }) => timing.durationMs), [617, 617]);
  const offsets = ({ keyframes }) => keyframes.map(({ offset }) => Math.round(offset * 1000) / 1000);
  assert.deepEqual(found.map(({ tracks }) => offsets(tracks[1])), [[0, 0.13, 0.4, 1], [0, 0.144, 0.444, 1]]);
  const paints = found.map(({ tracks }) => tracks[0].keyframes.map(({ value }) => value.layers[0].paint));
  const [start, half, full] = paints[1];
  assert.deepEqual([start, half, full].map(({ center }) => center.x.offset.value), [-18, 0, 0]);
  // The circle ends at 2.3 times half the diagonal, whatever the size of the control.
  close([start, half, full].map(({ radius }) => radius), [0, 0.5, 1].map((grown) => percent(230 * Math.SQRT1_2 * grown)));
  assert.deepEqual([start, half, full].map(({ glitter }) => glitter.phase), [1337, 1337.5, 1338]);
  assert.deepEqual([paints[0][0].color, paints[0][0].glitter, start.color], ["#3366cc99", undefined, undefined]);
  // The two parts of the curve run along the whole curve, whose slope has no step between them.
  const [first, second] = found[0].tracks[0].keyframes.map(({ easing }) => easing?.points);
  const slope = ([x, y], width, height) => (y * height) / (x * width);
  const [middle, end] = found[0].tracks[0].keyframes.slice(1).map(({ offset }) => offset);
  close(slope([1 - first[2], 1 - first[3]], middle, 0.5), slope(second, end - middle, 0.5));
  const fixed = motion(press({ radius: 20, turbulenceSeed: 5 })).animations[1].tracks[0].keyframes[2].value.layers[0].paint;
  close([fixed.radius, fixed.glitter.thickness, fixed.glitter.phase], [px(46), px(2.3), 6]);
  assert.match(reason(press({}, {})), /known only in playback/);
  assert.match(reason(press({ containedInkWell: false })), /does not cut off/);
  assert.equal(motion(press({ customBorder: call("StadiumBorder") })).animations.length, 0);
});

test("the items of a menu have their turns one after the other", () => {
  const turn = (index, count) => {
    const [enter, exit] = animations({ platform: "Flutter", motion: "widget", type: "SubmenuButton.item", arguments: { index, count } });
    return [enter.timing.easing.start, enter.timing.easing.end, exit.timing.easing.easing.start].map((share) => Math.round(share * 1000) / 1000);
  };
  assert.deepEqual([turn(0, 1), turn(1, 3), turn(2, 3)], [[0, 0.5, 0], [0.25, 0.75, 0.167], [0.5, 1, 0.333]]);
  assert.match(reason({ platform: "Flutter", motion: "widget", type: "MenuAnchor.item", arguments: { index: 1 } }), /not known: count/);
});

test("a box takes the way its spec or its change names", () => {
  const path = (platform, more) => animations({ platform, motion: "change", box: "both", ...more })[0].geometry.path;
  const arc = (given) => call("ArcAnimationSpec", given);
  assert.deepEqual(path("Compose", { spec: arc({ mode: "ArcMode.ArcAbove" }) }), { curve: { kind: "quarterEllipse", bend: "above" } });
  assert.deepEqual(path("Compose", { spec: arc({}) }), { curve: { kind: "quarterEllipse", bend: "below" } });
  assert.equal(path("Compose", { spec: arc({ mode: "ArcMode.ArcLinear" }) }), undefined);
  const [size] = animations({ platform: "Compose", motion: "change", box: "size", spec: arc({ durationMillis: 500, delayMillis: 20, easing: "LinearEasing" }) });
  assert.deepEqual([size.geometry, size.timing.durationMs, size.timing.delayMs], [{ changes: "size" }, 500, 20]);
  assert.match(reason({ platform: "Compose", motion: "change", inputs: ["Modifier.alpha"], spec: arc({}) }), /moves along an arc/);
  const flutter = (type) => path("Flutter", { path: call(type), spec: call("ImplicitlyAnimatedWidget", { duration: 100 }) });
  assert.deepEqual(flutter("MaterialRectCenterArcTween"), { curve: { kind: "circleArc" }, points: "center" });
  const android = (way) => ({ platform: "Android", motion: "change", box: "both", path: way, spec: call("animation", { duration: 300 }) });
  assert.deepEqual(path("Android", android(call("arcMotion", { minimumHorizontalAngle: 15 }))), { curve: { kind: "limitedArc", minAcross: 15, minDown: 0, max: 70 } });
  close(path("Android", android(call("patternPathMotion", { patternPathData: "M10 10 L10 30 Q20 30 30 10" }))), {
    curve: { kind: "pattern", segments: [[0, 1 / 3, 0, 2 / 3, 0, 1], [1 / 3, 1, 2 / 3, 2 / 3, 1, 0]] },
  });
  for (const [data, why] of [["M0 0 L10 0 L0 0", /end where it starts/], ["M0 0 A5 5 0 0 1 10 0", /no form in the model/], ["L", /./]])
    assert.match(reason(android(call("patternPathMotion", { patternPathData: data }))), why);
  assert.match(reason(android("pathMotion")), /builds the transition itself/);
});

/** The number that a keyframe of `track` has at `time`, on the straight way between two. */
function numberAt({ timing, tracks: [{ keyframes }] }, time) {
  const read = ({ value }) => value.operations?.[0].scale.x ?? value.value;
  const share = Math.min(time / timing.durationMs, 1);
  const next = Math.max(keyframes.findIndex(({ offset }) => offset >= share), 1);
  const [from, to] = [keyframes[next - 1], keyframes[next]];
  return read(from) + ((read(to) - read(from)) * (share - from.offset)) / (to.offset - from.offset);
}

test("a bar over a pulled list has the sizes of Flutter's own", () => {
  const { space, title } = read("fixtures/native-motion/samples.json").flutter.pulledBars;
  const spring = "BouncingScrollPhysics.rubberBandSpring";
  const parts = (type, role, given, pull, more) =>
    animations({ platform: "Flutter", motion: "widget", type, role, arguments: given, spec: call("BouncingScrollSimulation", { position: -pull, velocity: 0, leadingExtent: 0, trailingExtent: 1000, spring }), ...more });
  // Flutter ends the movement at once when it is less than a device pixel from its end.
  const moving = (samples) => samples.slice(1).filter(([height]) => height > samples[0][0]);
  const same = (animation, samples, column, within) =>
    moving(samples).forEach((sample, index) => {
      const actual = numberAt(animation, index * 20);
      assert.ok(Math.abs(actual - sample[column]) < within, `${animation.tracks[0].property} at ${index * 20}: ${actual}, not ${sample[column]}`);
    });
  const stretchModes = ["StretchMode.zoomBackground", "StretchMode.blurBackground", "StretchMode.fadeTitle"];
  for (const { pull, samples } of space) {
    const extent = samples[0][0];
    const [bar] = parts("SliverAppBar", "bar", { stretch: true }, pull, { extent });
    same(bar, samples, 0, 0.11);
    const [grows, blurs] = parts("FlexibleSpaceBar", "background", { stretchModes }, pull, { extent });
    same(grows, samples, 1, 0.11);
    same(blurs, samples, 2, 0.05);
    assert.match(blurs.target, /blur$/);
    const [fades] = parts("FlexibleSpaceBar", "title", { stretchModes }, pull, {});
    same(fades, samples, 3, 0.0025);
    assert.equal(parts("FlexibleSpaceBar", "background", {}, pull, { extent }).length, 1);
    assert.equal(parts("FlexibleSpaceBar", "title", {}, pull, {}).length, 0);
  }
  for (const { pull, samples } of title) {
    const [[height, , content, container, extent]] = samples;
    const sizes = { container: { width: container }, content: { width: content } };
    same(parts("CupertinoSliverNavigationBar", "bar", { stretch: true }, pull, { extent: height })[0], samples, 0, 0.11);
    const [magnified] = parts("CupertinoSliverNavigationBar", "title", { stretch: true }, pull, { extent, sizes });
    if (content < container) same(magnified, samples, 1, 0.0005);
    else assert.deepEqual([magnified, ...samples.map(([, scale]) => scale).filter((scale) => scale !== 1)], [undefined]);
    assert.equal(parts("CupertinoSliverNavigationBar", "bar", {}, pull, { extent: height }).length, 0);
  }
});

test("a stretch of Flutter follows the strength that the application animates", () => {
  const [{ tracks: [{ property, keyframes }] }] = animations({ platform: "Flutter", motion: "animate", input: "widgets.StretchEffect.stretchStrength", axis: "Axis.vertical", values: { from: 0, to: -0.5 }, spec: { type: "ImplicitlyAnimatedWidget", arguments: { duration: 200 } } });
  assert.equal(property, "filter");
  assert.deepEqual(keyframes.map(({ value }) => value.operations), [[{ kind: "edgeStretch", x: 0, y: 0 }], [{ kind: "edgeStretch", x: 0, y: -0.5 }]]);
});

test("a simulation is where Flutter's own class is at each tenth of a second", () => {
  const { bouncing, clamped } = read("fixtures/native-motion/samples.json").flutter;
  const spring = call("SpringDescription", { mass: 0.5, stiffness: 100, ratio: 1.1 });
  const places = (type, given) => {
    const [{ timing, tracks }] = animations({ platform: "Flutter", motion: "animate", input: "widgets.Positioned.top", unit: "dp", spec: call(type, given) });
    const frames = tracks[0].keyframes.map(({ offset, value }) => [offset * timing.durationMs, value.value]);
    return (time) => {
      const next = frames.findIndex(([at]) => at > time);
      if (next < 0) return frames.at(-1)[1];
      const [[t0, from], [t1, to]] = [frames[next - 1], frames[next]];
      return from + ((to - from) * (time - t0)) / (t1 - t0);
    };
  };
  const same = (at, samples) => samples.forEach(([place], tenth) => assert.ok(Math.abs(at(tenth * 100) - place) < 0.06, `${at(tenth * 100)}, not ${place}`));
  for (const { position, velocity, samples } of bouncing) same(places("BouncingScrollSimulation", { position, velocity, leadingExtent: 0, trailingExtent: 1000, spring }), samples);
  for (const { friction, xMin, xMax, dxMin, dxMax, samples } of clamped) same(places("ClampedSimulation", { simulation: call("FrictionSimulation", friction), xMin, xMax, dxMin, dxMax }), samples);
  // A steady loss of speed besides the drag (ScrollDecelerationRate.fast): Flutter's content stops
  // at 557.0052 (BouncingScrollPhysics.fast in fixtures/native-motion/flutter-physics.json).
  const tolerance = { velocity: 20, distance: 1, frame: 0.016 };
  const steady = (constantDeceleration) => places("BouncingScrollSimulation", { position: 100, velocity: 2000, leadingExtent: 0, trailingExtent: 1000, spring, constantDeceleration, tolerance })(5000);
  assert.ok(Math.abs(steady(1400) - 557.0052) < 0.06, `${steady(1400)}, not 557.0052`);
  assert.ok(Math.abs(steady(0) - 557.0052) > 100, "without the steady loss the content goes further");
});

test("a scroll indicator fades and a cursor blinks as their platform lets them", () => {
  const mark = (platform, type, given, more) => animations({ platform, motion: "widget", type, arguments: given, ...more })[0];
  const bar = mark("Flutter", "CupertinoScrollbar", { thumbColor: "#00000080", trackColor: "#ff0000" });
  assert.deepEqual([bar.trigger, bar.timing.delayMs, bar.timing.durationMs], [{ kind: "gesture" }, 1200, 250]);
  assert.deepEqual(bar.tracks, [{ property: "scrollbarColor", keyframes: [
    { offset: 0, value: { kind: "scrollbarColor", thumb: "#00000080", track: "#ff0000" } },
    { offset: 1, value: { kind: "scrollbarColor", thumb: "#00000000", track: "#ff000000" } },
  ] }]);
  const compose = mark("Compose", "nonInteractiveScrollbar", { thumbColor: "#123456", fadeDelayMillis: 700 });
  assert.deepEqual([compose.timing.delayMs, compose.timing.durationMs, compose.timing.fill], [700, 250, "both"]);
  const android = mark("Android", "scrollbars", { scrollbarThumbVertical: "#123456" });
  assert.deepEqual([android.timing.delayMs, android.timing.durationMs, android.timing.easing, android.timing.fill], [750, 250, undefined, "both"]);

  // The share of the cursor's opacity just after each change that Flutter's own cursor made.
  const { jumps, fades } = read("fixtures/native-motion/samples.json").flutter.blinking;
  for (const [cursorOpacityAnimates, changes] of [[false, jumps], [true, fades]]) {
    const cursor = mark("Flutter", "EditableText", { cursorColor: "#0088ff", cursorOpacityAnimates });
    assert.deepEqual([cursor.trigger, cursor.timing.durationMs, cursor.timing.iterations], [undefined, 1000, "infinite"]);
    const frames = cursor.tracks[0].keyframes;
    for (const [time, opacity] of changes) {
      // The second round of the measurement starts a frame of it late.
      const within = ((time + 0.5) % 1000) / 1000;
      const { value } = frames.findLast(({ offset }) => offset <= within);
      assert.ok(Math.abs(parseInt(value.value.slice(7) || "ff", 16) / 255 - opacity) < 0.005, `${time} ms: ${value.value}, not ${opacity}`);
    }
  }
  assert.match(reason({ platform: "Flutter", motion: "widget", type: "TextField", arguments: { cursorColor: "#0088ff" } }), /platform decides/);
  assert.match(reason({ platform: "Flutter", motion: "widget", type: "Scrollbar", arguments: {} }), /not known: thumbColor/);
});

test("the way back has its own length and reads its curve from the end", () => {
  const change = (spec, backwards) => ({ platform: "Flutter", motion: "change", box: "size", spec, backwards });
  assert.match(reason(change(call("ExpansionTile"))), /does not say which one runs/);
  const back = (spec) => animations(change(spec, true))[0].timing;
  // easeIn from its end to its start is the curve turned around: it ends slowly.
  assert.deepEqual(back(call("ExpansionTile")).easing, { kind: "flipped", easing: { kind: "cubicBezier", points: [0.42, 0, 1, 1] } });
  assert.equal(back(call("RawTooltip")).durationMs, 75);
  assert.deepEqual(back(call("PopupMenuButton")).easing, { kind: "flipped", easing: { kind: "interval", start: 0, end: 2 / 3, easing: { kind: "linear" } } });
  // A hero returns along the curve it came by, unless it names another one.
  const [, hero] = animations({ platform: "Flutter", motion: "shared", type: "Hero", arguments: {}, matched: "other", backwards: true });
  assert.deepEqual(hero.timing.easing, { kind: "cubicBezier", points: [0.4, 0, 0.2, 1] });
  const [first, second] = animations({ platform: "Flutter", motion: "widget", type: "AnimatedCrossFade", arguments: { duration: 100, reverseDuration: 50, firstCurve: "Curves.easeIn" }, backwards: true });
  assert.deepEqual([first.timing.durationMs, first.timing.easing.kind, second.timing.easing], [50, "flipped", undefined]);
});

test("Flutter widgets animate their content", () => {
  const widget = (type, given) => animations({ platform: "Flutter", motion: "widget", type, arguments: given });
  const image = widget("FadeInImage", {});
  assert.deepEqual(image.map(({ trigger, timing }) => [trigger.phase, timing.delayMs ?? 0, timing.durationMs]), [["enter", 300, 700], ["exit", 0, 300]]);
  const [, out] = widget("AnimatedSwitcher", { duration: 200, switchOutCurve: "Curves.easeIn" });
  assert.equal(out.timing.durationMs, 200);
  assert.equal(out.timing.easing.kind, "flipped");
  const cross = widget("AnimatedCrossFade", { duration: 100 });
  assert.deepEqual(cross[2].geometry, { changes: "size", anchor: { x: 0.5, y: 0 }, clip: true });
  // api.flutter.dev AnimatedCrossFade.alignment: "How the child should be aligned while the size is animating."
  const anchorOf = (type, alignment) => widget(type, { duration: 100, alignment }).at(-1).geometry.anchor;
  for (const type of ["AnimatedCrossFade", "AnimatedSize"]) {
    assert.deepEqual(anchorOf(type, "Alignment.bottomRight"), { x: 1, y: 1 });
    // An alignment counts from the center: -1 is the left or the top edge.
    assert.deepEqual(anchorOf(type, { type: "Alignment", arguments: { x: 0.5, y: -1 } }), { x: 0.75, y: 0 });
    assert.deepEqual(anchorOf(type, { type: "AlignmentDirectional", arguments: { start: 1, y: 0 } }), { x: 1, y: 0.5 });
  }
});

test("an edge of Android glows before version 12", () => {
  const glow = (more) => ({ platform: "Compose", motion: "widget", type: "OverscrollConfiguration", arguments: { glowColor: "#ff000080", drawPadding: { top: 8 } }, impact: { side: "top", velocity: 2000 }, ...more });
  assert.match(reason(glow()), /does not say which one runs/);
  assert.match(reason(glow({ apiLevel: 30, impact: { side: "top", pulled: 0.2 } })), /known only in playback/);
  assert.match(reason(glow({ apiLevel: 30, impact: undefined })), /known only in playback/);
  const { animations: [shown], parts: [{ style }] } = motion(glow({ apiLevel: 30 }));
  const styled = Object.fromEntries(style.map(({ property, value }) => [property, value.value]));
  // EdgeEffect gives the color an opacity of its own and pads the glow away from the edge.
  assert.deepEqual([styled.background, styled.top, styled.left], ["#ff0000", 8, 0]);
  assert.ok(Math.abs(styled.maxHeight - 120 * (1 - Math.cos(Math.PI / 6))) < 1e-9);
  assert.equal(shown.timing.durationMs, 640.15);
  const [scales, opacities] = shown.tracks.map(({ keyframes }) => keyframes.map(({ value }) => value.operations?.[0].scale.y ?? value.value));
  assert.deepEqual([scales, opacities.map((one) => Number(one.toFixed(9)))], [[0, 1, 0], [0.09, 0.12, 0]]);
  const view = (velocity) => animations({ platform: "Android", motion: "widget", type: "EdgeEffect", arguments: {}, apiLevel: 30, impact: { side: "bottom", velocity } })[0].tracks[1].keyframes[1].value.value;
  assert.deepEqual([1000, -9000].map(view), [0.09, 0.15]);
});

// The strengths of the stretch at the edge of Android, by the time in seconds.
function stretches(impact, more) {
  const [animation, ...rest] = animations({ platform: "Compose", motion: "widget", type: "overscroll", arguments: {}, apiLevel: 34, impact, ...more });
  assert.equal(rest.length, 0);
  const { timing, tracks: [{ property, keyframes }] } = animation;
  assert.equal(property, "filter");
  return keyframes.map(({ offset, value: { operations: [{ kind, x, y }] } }) => ({ kind, x, y, time: (offset * timing.durationMs) / 1000 }));
}

test("an edge of Android stretches the content since version 12", () => {
  // The equation of the spring in small steps, by the numbers of EdgeEffect.
  const [frequency, ratio, length] = [24.657, 0.98, 2000];
  const followed = (distance, speed) => {
    const seen = [];
    for (let step = 0; step < 200000; step++) {
      if (step % 10 === 0) seen.push(0.016 * (distance + 1 - Math.exp((-distance * Math.E) / 0.33)));
      if (speed < 0 && speed * length >= -200 && distance * length < 8) distance = Math.max(distance - (200 / length) * 1e-5, 0);
      else {
        speed -= (frequency * frequency * distance + 2 * ratio * frequency * speed) * 1e-5;
        distance += speed * 1e-5;
        if (distance > 1) [distance, speed] = [1, 0];
      }
    }
    return (time) => seen[Math.round(time * 10000)];
  };
  for (const [impact, start] of [
    [{ velocity: 4000 }, [0, (4000 * 13) / length]],
    [{ velocity: -20000 }, [0, (20000 * 13) / length]],
    [{ pulled: 0.4, velocity: 900 }, [0.4, 0]],
  ]) {
    const expected = followed(...start);
    for (const { time, x, y } of stretches({ side: "top", length, ...impact })) {
      assert.equal(x, 0);
      assert.ok(Math.abs(y - expected(time)) < 3e-4, `${JSON.stringify(impact)} at ${time}: ${y}, not ${expected(time)}`);
    }
  }
  const one = (side) => stretches({ side, length, velocity: 4000 })[2];
  assert.ok(one("bottom").y < 0 && one("left").x > 0 && one("right").x < 0 && one("right").y === 0);
  assert.deepEqual(stretches({ side: "bottom", length, velocity: 4000 }, { platform: "Android", type: "EdgeEffect" }), stretches({ side: "bottom", length, velocity: 4000 }));
  assert.match(reason({ platform: "Compose", motion: "widget", type: "overscroll", arguments: {}, apiLevel: 34, impact: { side: "top", velocity: 1 } }), /length of the scroller/);
});

test("Compose draws the overscroll effect that the scroller has", () => {
  const drawn = (overscrollEffect) => {
    const { animations: made, unresolved } = convertMotion([{ from, platform: "Compose", motion: "widget", type: "overscroll", arguments: { overscrollEffect }, apiLevel: 34, impact: { side: "top", velocity: 4000, length: 2000 } }], { target: "list" });
    return unresolved[0]?.reason ?? made.length;
  };
  const chosen = { type: "rememberOverscrollEffect" };
  assert.deepEqual([undefined, chosen, { type: "ScrollableDefaults.overscrollEffect" }, { type: "OverscrollFactory.createOverscrollEffect" }].map(drawn), [1, 1, 1, 1]);
  assert.equal(drawn({ type: "withoutEventHandling", arguments: { overscrollEffect: chosen } }), 1);
  assert.deepEqual([null, { type: "withoutVisualEffect", arguments: { overscrollEffect: chosen } }].map(drawn), [0, 0]);
  assert.match(drawn({ type: "MyEffect" }), /builds the transition itself/);
});

test("a glow of Flutter comes at the ends that its indicator shows", () => {
  const sides = (given) => ["leading", "trailing"].map((side) => {
    const made = convertMotion([{ from, platform: "Flutter", motion: "widget", type: "GlowingOverscrollIndicator", arguments: { color: "#ff0000", ...given }, impact: { side, velocity: 2000 } }], { target: "list" });
    return made.parts?.map(({ id }) => id.replace("list/", "")).join() ?? "";
  });
  assert.deepEqual(sides({ axisDirection: "AxisDirection.down" }), ["glow-top", "glow-bottom"]);
  assert.deepEqual(sides({ axisDirection: "AxisDirection.left" }), ["glow-right", "glow-left"]);
  assert.deepEqual(sides({ axisDirection: "AxisDirection.down", showLeading: false }), ["", "glow-bottom"]);
  assert.deepEqual(sides({ axisDirection: "AxisDirection.down", showTrailing: false }), ["glow-top", ""]);
});

test("Flutter builders convert where they return a transition of the framework", () => {
  const switcher = (transitionBuilder) => [{ from, platform: "Flutter", motion: "widget", type: "AnimatedSwitcher", arguments: { duration: 200, transitionBuilder } }];
  const reason = (built) => convertMotion(switcher(built), { target: "card" }).unresolved[0]?.reason;
  const fade = (opacity, child = "child") => ({ type: "FadeTransition", arguments: { opacity, child } });
  assert.equal(reason(fade("animation")), undefined);
  assert.match(reason({ type: "MyOwnTransition", arguments: {} }), /^The builder of the application decides.*MyOwnTransition/);
  assert.match(reason(fade("animation", { type: "Padding", arguments: {} })), /^The builder of the application decides.*Padding/);
  assert.match(reason(fade({ type: "MyTween", arguments: {} })), /^The builder of the application decides/);
  assert.match(reason(fade({ type: "Tween", arguments: { begin: 0, end: 0.5 } })), /^The built transition does not leave/);
  assert.match(reason({ type: "SlideTransition", arguments: { position: "animation" } }), /^The built transition does not leave/);
});

test("Android animation resources combine as sets", () => {
  const effect = (type, given, children) => ({ platform: "Android", motion: "effect", type, arguments: given, children });
  const set = effect("set", { duration: 300, interpolator: "@android:anim/linear_interpolator", startOffset: 50 }, [
    { type: "alpha", arguments: { fromAlpha: 0, toAlpha: 1, startOffset: 10 } },
    { type: "translate", arguments: { fromYDelta: "50%", toYDelta: 0 } },
    { type: "rotate", arguments: { fromDegrees: 0, toDegrees: 90, pivotX: "0%", pivotY: "0%" } },
  ]);
  const [alpha, move, turn] = animations(set);
  assert.deepEqual([alpha.timing.delayMs, alpha.timing.durationMs, alpha.timing.fill], [60, 300, "backwards"]);
  assert.deepEqual(values(alpha.tracks[0]), [[0, 0], [1, 1]]);
  assert.deepEqual(values(move.tracks[0])[0], [0, [{ translate: { x: px(0), y: percent(50) } }]]);
  // The corner goes to the origin, turns there, and goes back.
  const back = { translate: { x: percent(-50), y: percent(-50) } };
  assert.deepEqual(turn.tracks[0].keyframes[1].value.operations, [{ translate: { x: percent(50), y: percent(50) } }, { rotate: { degrees: 90 } }, back]);
  assert.equal(turn.tracks[0].keyframes[1].composition, "add");
  const [, across] = animations({ ...effect("translate", { fromXDelta: "25%p", toXDelta: 0, fromYDelta: "-100%p", toYDelta: 0, duration: 100 }) }).flatMap(({ tracks }) => [0, values(tracks[0])[0]]);
  const still = { translate: { x: percent(0), y: percent(0) } };
  assert.deepEqual(across, [0, [{ translateInContainer: { x: 25, y: -100 } }, still]]);
  assert.match(reason(effect("scale", { fromXScale: "50%p", toXScale: 1, fromYScale: 1, toYScale: 1, duration: 100 })), /share of the parent/);
  assert.deepEqual(animations(effect("alpha", { fromAlpha: 0, toAlpha: 1, duration: 100 }))[0].timing.easing, { kind: "halfCosine" });
});

test("what the documentation leaves open is a reason, not a guess", () => {
  const spec = (platform, value) => reason({ platform, motion: "animate", input: platform === "WinUI" ? "Opacity" : "opacity", values: { from: 0, to: 1 }, spec: value });
  assert.match(spec("WinUI", call("DoubleAnimation", { Duration: "0:0:1", EasingFunction: call("BounceEase") })), /in words/);
  assert.match(spec("Compose", call("splineBasedDecay")), /speed at the start/);
  assert.match(spec("WinUI", call("DoubleAnimation", {})), /automatic/);
  assert.match(spec("iOS", call("UIView.animateWithDamping", { withDuration: 1, usingSpringWithDamping: 0.5, initialSpringVelocity: 3 })), /positive start speed/);
  assert.match(spec("iOS", call("repeatForever", { animation: "bouncy" })), /one repetition of a spring/);
  assert.match(spec("iOS", call("easeIn", { duration: 1, wobble: 2 })), /does not read an argument: wobble/);
  assert.match(spec("iOS", "somethingElse"), /not known: somethingElse/);
});

const widget = (platform, type, given = {}, more = {}, options = {}) => animations({ platform, motion: "widget", type, arguments: given, ...more }, options);
const starts = ({ tracks }) => tracks[0].keyframes.find(({ value }) => value !== undefined).value;

test("Compose content changes with its published defaults", () => {
  const [fade, grow, out, size] = widget("Compose", "AnimatedContent");
  assert.deepEqual([fade, grow, out].map(({ timing }) => [timing.delayMs ?? 0, timing.durationMs]), [[90, 220], [90, 220], [0, 90]]);
  assert.deepEqual(starts(grow).operations, [{ scale: { x: 0.92, y: 0.92 } }]);
  assert.deepEqual([size.geometry, size.timing.easing.stiffness], [{ changes: "size", anchor: { x: 0, y: 0 }, clip: true }, 400]);
  assert.equal(widget("Compose", "AnimatedContent", { sizeAnimationSpec: null }).length, 3);
  const [alpha, scale] = widget("Compose", "animateFloatingActionButton", { alignment: "BottomEnd" });
  close([alpha, scale].map(({ timing }) => timing.easing.stiffness), [3800, 1400]);
  const [slide] = widget("Compose", "HorizontalSharedAxisNavigationTransitions.backwardTransform");
  assert.deepEqual(starts(slide).operations[0].translate.x, percent(-20));
});

test("Flutter pages come and go along the published curves", () => {
  const x = (animation) => starts(animation).operations[0].translate.x.value;
  const [enter, exit] = widget("Flutter", "CupertinoPageTransition");
  assert.deepEqual([x(enter), x(exit), enter.timing.durationMs, enter.timing.easing.kind], [100, 100, 500, "bezierPath"]);
  assert.equal(x(widget("Flutter", "CupertinoPageTransition", {}, {}, { direction: "rtl" })[0]), -100);
  assert.equal(widget("Flutter", "CupertinoPageTransition", { linearTransition: true })[0].timing.easing, undefined);
  const covered = widget("Flutter", "CupertinoPageTransition.delegatedTransition");
  close(covered.map(x), [-100 / 3, -100 / 3]);
  const forwards = widget("Flutter", "PredictiveBackPageTransitionsBuilder");
  assert.deepEqual(forwards.map(({ trigger, timing }) => [trigger.phase, timing.durationMs]), [["enter", 450], ["enter", 450], ["exit", 450], ["exit", 450]]);
  assert.equal(forwards[2].timing.easing.end, 0.25);
  // The card slides away, and then its place closes from 40% of the second part on.
  const [away, close_] = widget("Flutter", "Dismissible");
  assert.deepEqual([x(away), away.timing.durationMs, close_.timing.delayMs, close_.timing.easing.start], [100, 200, 200, 0.4]);
  assert.match(reason({ platform: "Flutter", motion: "widget", type: "ZoomPageTransitionsBuilder", arguments: {} }), /not known: color/);
  const under = widget("Flutter", "PredictiveBackFullscreenPageTransitionsBuilder", { fallbackColor: "#112233" }).find(({ target }) => target !== "card");
  assert.deepEqual([under.target, values(under.tracks[0]), under.timing.fill], ["card/veil-before", [[0, "#11223300"], [1, "#11223399"]], undefined]);
});

test("Android layouts and transitions have the framework's defaults", () => {
  const layout = widget("Android", "animateLayoutChanges");
  assert.deepEqual(layout.map(({ timing }) => [timing.delayMs ?? 0, timing.durationMs, timing.easing.kind]), [[0, 300, "halfCosine"], [0, 300, "halfCosine"], [0, 300, "flipped"]]);
  assert.deepEqual(widget("Android", "fade.fade_in", { duration: 120 }).map(({ trigger, timing }) => [trigger.phase, timing.durationMs]), [["enter", 120]]);
  assert.deepEqual(widget("Android", "changeBounds.resizeClip")[0].geometry, { changes: "both", keepsPlace: true, keepsContent: true, clip: true });
  // Views are laid out once: those around a changing one, and its content, are at their last place.
  for (const [box, kept] of [["both", true], ["size", true], ["position", undefined]]) {
    const [{ geometry }] = animations({ platform: "Android", motion: "change", box, spec: call("animation", { duration: 300 }) });
    assert.deepEqual([geometry.changes, geometry.keepsPlace, geometry.keepsContent], [box, kept, kept]);
  }
  assert.equal(widget("Android", "exitFadeDuration", { duration: 80 })[0].timing.easing, undefined);
});

test("a window that slides away has its edges extended", () => {
  const extend = (given, size) => ({ platform: "Android", motion: "effect", type: "extend", arguments: given, size });
  const [{ timing, tracks: [{ property, keyframes }] }] = animations(extend({ fromExtendRight: "10%", toExtendRight: "10%", toExtendTop: 5, fromExtendLeft: -3, duration: 450 }, { width: 400, height: 800 }));
  const sides = keyframes.map(({ value: { operations: [{ kind, ...lengths }] } }) => [kind, ...Object.values(lengths).map(({ value }) => value)]);
  // A compiled resource holds 10% as 0.10000002 (android-complex.mjs).
  const tenth = complexOf(10, 0.01) * 400;
  assert.deepEqual([property, timing.durationMs, sides], ["filter", 450, [["edgeExtend", 0, tenth, 0, 0], ["edgeExtend", 5, tenth, 0, 0]]]);
  assert.match(reason(extend({ toExtendLeft: "10%", duration: 450 })), /size of the window/);
});

test("a list of pictures shows each for its own time, once or again and again", () => {
  const pictures = ["#ff0000", "#00ff00", "#0000ff"].map((value) => ({ kind: "color", value }));
  const list = (more, given) => ({ platform: "Android", motion: "pictures", pictures, spec: call("animation-list", { durations: [50, 100, 50], ...given }), ...more });
  const [again] = animations(list({ asBackground: true }));
  assert.deepEqual([again.target, again.timing], ["card", { durationMs: 200, iterations: "infinite", fill: "forwards" }]);
  assert.deepEqual(again.tracks[0].keyframes.map(({ offset, value }) => [offset, value.value]), [[0, "#ff0000"], [0.25, "#00ff00"], [0.75, "#0000ff"], [1, "#0000ff"]]);
  const { animations: [once], parts } = motion(list({}, { oneshot: true }));
  assert.deepEqual([once.target, once.timing, parts[0].place], ["card/pictures", { durationMs: 200, fill: "forwards" }, "inside"]);
  assert.match(reason(list({}, { durations: [50] })), /time of each picture/);
});

test("a slide crosses its container as the Compose host draws it", () => {
  const { slides } = read("fixtures/native-motion/samples.json").compose;
  assert.equal(slides.length, 16);
  for (const { towards, contentAlignment, resizes, sizes: [first, next], comes, goes } of slides) {
    const across = /Up|Down/.test(towards);
    const [side, axis] = across ? ["height", "y"] : ["width", "x"];
    const box = (length) => ({ [side]: length });
    const moved = (type, arguments_, sizes) => {
      const [{ tracks: [{ keyframes }] }] = animations({ platform: "Compose", motion: "transition", transition: call(type, { towards, contentAlignment, ...arguments_ }), sizes });
      const [first, last] = keyframes.find(({ value: found }) => found).value.operations;
      const { translateInContainer: by, translate } = last ? { ...first, ...last } : { translateInContainer: { x: 0, y: 0 }, ...first };
      return (by[axis] * sizes.container[side] + translate[axis].value * sizes.content[side]) / 100;
    };
    // The container of an enter still has the size of the content before it. It takes the new
    // size at once or on the way, and its alignment moves the content too.
    const share = contentAlignment === "Center" ? 0.5 : 0;
    const [before, after] = [resizes ? first : next, next];
    const enters = moved("slideIntoContainer", {}, { content: box(next), container: box(next), containerBefore: box(first) });
    assert.deepEqual([comes[0], comes[5]].map((place, i) => place - ((before - next) * share * (i ? 0.5 : 1))), [enters, enters / 2], `${towards} ${contentAlignment} ${resizes}`);
    const exits = moved("slideOutOfContainer", {}, { content: box(first), container: box(after) });
    assert.equal((goes[9] - goes[0] - (after - before) * share * 0.9) / 0.9, exits, `${towards} ${contentAlignment} ${resizes}`);
  }
});

test("a slide goes to the edge of its container", () => {
  const slide = (given, options) => widget("Android", "slide", given, {}, options);
  const end = ({ tracks }) => tracks[0].keyframes.find(({ value }) => value).value.operations[0].translateInContainer;
  const [enter, exit] = slide({});
  assert.deepEqual([enter, exit].map(({ trigger, timing }) => [trigger.phase, timing.durationMs, timing.easing.kind]), [["enter", 300, enter.timing.easing.kind], ["exit", 300, exit.timing.easing.kind]]);
  assert.deepEqual([end(enter), end(exit)], [{ x: 0, y: 100 }, { x: 0, y: 100 }]);
  assert.notDeepEqual(enter.timing.easing, exit.timing.easing);
  const both = slide({ slideEdge: "start", interpolator: "linear" });
  assert.deepEqual(both.map((one) => [end(one).x, one.timing.easing]), [[-100, undefined], [-100, undefined]]);
  assert.deepEqual(end(slide({ slideEdge: "start" }, { direction: "rtl" })[0]).x, 100);
  assert.deepEqual(["top", "right"].map((slideEdge) => end(slide({ slideEdge })[0])), [{ x: 0, y: -100 }, { x: 100, y: 0 }]);
});

test("a place in the parent is a distance from where layout puts the node", () => {
  const moved = (platform, input, from, to, place) => ({ platform, motion: "animate", input, values: { from, to }, unit: "dp", spec: call("animator", { duration: 100 }), place });
  const [right] = animations(moved("Android", "x", 30, 130, { x: 30, y: 8 }));
  assert.deepEqual(values(right.tracks[0]), [[0, [{ translate: { x: { value: 0, unit: "dp" }, y: px(0) } }]], [1, [{ translate: { x: { value: 100, unit: "dp" }, y: px(0) } }]]]);
  assert.match(reason(moved("Android", "y", 0, 10)), /where layout puts the node is not known/);
});

test("two properties follow the coordinates of a path at one speed", () => {
  const follow = (inputs, pathData, more) => ({ platform: "Android", motion: "animate", inputs, pathData, unit: "px", spec: call("animator", { duration: 300 }), ...more });
  const amounts = ({ keyframes }, axis) => keyframes.map(({ offset, value }) => [offset, value.operations[0].translate[axis].value]);
  // A corner, whose first side is three quarters of the way.
  const [{ tracks }] = animations(follow(["translationX", "translationY"], "M0 0L90 0L90 30"));
  close([amounts(tracks[0], "x"), amounts(tracks[1], "y")], [[[0, 0], [0.75, 90], [1, 90]], [[0, 0], [0.75, 0], [1, 30]]]);
  // The points of a quarter circle are on it, and those between them half a pixel off at most.
  const k = 100 * 0.5522847498;
  const [{ tracks: [across, down] }] = animations(follow(["x", "y"], `M0 100C0 ${100 - k} ${100 - k} 0 100 0`, { place: { x: 0, y: 100 } }));
  const [x, y] = [amounts(across, "x"), amounts(down, "y")];
  assert.ok(x.length > 4);
  const radius = (px_, py) => Math.hypot(px_ - 100, py);
  x.forEach(([offset, value], index) => {
    assert.ok(Math.abs(radius(value, y[index][1]) - 100) < 0.05);
    assert.ok(Math.abs(Math.atan2(-y[index][1], 100 - value) / (Math.PI / 2) - offset) < 0.002, `${offset}`);
    if (index) assert.ok(radius((value + x[index - 1][1]) / 2, (y[index][1] + y[index - 1][1]) / 2) > 99.45);
  });
  assert.match(reason(follow([undefined, undefined], "M0 0L1 1")), /not known/);
  assert.match(reason(follow(["translationX"], "M0 0")), /starts at a point/);
});

test("a marquee runs its content and a copy past the box", () => {
  const marquee = (platform, given, sizes, options) => widget(platform, platform === "Compose" ? "basicMarquee" : "marquee", given, { sizes }, options);
  const shape = ([{ timing, tracks }]) => [timing, tracks[0].keyframes.map(({ offset, value }) => [offset, value.operations[0].translate.x.value]), tracks[2].keyframes[0].value.value];
  const wide = (content, container) => ({ content: { width: content }, container: { width: container } });
  const sizes = wide(150, 90);
  // 150 and a third of 90 at 30 a second.
  assert.deepEqual(shape(marquee("Compose", {}, sizes)), [{ durationMs: 7200, iterations: 3 }, [[0, 0], [1 / 6, 0], [1, -180]], 180]);
  assert.deepEqual(shape(marquee("Android", {}, sizes)), [{ durationMs: 7200, iterations: 3 }, [[0, 0], [5 / 6, -180], [1, -180]], 180]);
  const [focused, , space] = shape(marquee("Compose", { animationMode: "MarqueeAnimationMode.WhileFocused", iterations: "Int.MAX_VALUE", spacing: call("MarqueeSpacing", { spacing: 50 }) }, sizes));
  assert.deepEqual([focused.delayMs, focused.iterations, space], [-1200, "infinite", 200]);
  assert.equal(shape(marquee("Android", { marqueeRepeatLimit: -1 }, sizes))[0].iterations, "infinite");
  assert.equal(shape(marquee("Compose", {}, sizes, { direction: "rtl" }))[2], -180);
  assert.deepEqual(marquee("Compose", {}, wide(90, 90)), []);
  assert.deepEqual(marquee("Compose", { iterations: 0 }, sizes), []);
  assert.match(reason({ platform: "Compose", motion: "widget", type: "basicMarquee", arguments: {} }), /size of the content and its container: content/);
});

test("a smooth curve needs numbers and points that go forwards", () => {
  const keyframes = (input, values, frame) => ({ platform: "Compose", motion: "animate", input, unit: "px", values, spec: call("keyframesWithSpline", { at: [{ at: 100, ...frame }] }) });
  assert.match(reason(keyframes("translationX", { from: 0, to: 1 }, { value: 1, using: "EaseIn" })), /curve of its own/);
  assert.match(reason(keyframes("translationX", { to: 1 }, { value: 1 })), /needs numbers/);
  const through = (x1, x2) => call("ImplicitlyAnimatedWidget", { duration: 100, curve: call("CatmullRomCurve", { controlPoints: [{ dx: x1, dy: 0.5 }, { dx: x2, dy: 0.5 }] }) });
  assert.match(reason({ platform: "Flutter", motion: "animate", input: "opacity", values: { from: 0, to: 1 }, spec: through(0.9, 0.1) }), /back in time/);
});
