// A Compose layer that paints into a picture of its own cuts its content at its box. The host
// measured where a red child that is wider than the layer begins and ends (`layerCuts`).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { nativeMotion } from "../../adapters/native-map/motion-facts.mjs";
import { convertElement } from "./convert.mjs";

const { layerCuts: measured, fadeCuts: faded } = JSON.parse(readFileSync(new URL("../../fixtures/native-motion/samples.json", import.meta.url))).compose;
const from = { syntax: "modifier", text: "sample", location: { file: "a.kt", line: 1, column: 1, start: 0, end: 6 } };
const LAYER = "androidx.compose.ui.graphics.GraphicsLayer";
const v = (value, unit) => (unit ? { value, unit } : { value });
const convert = (...calls) => convertElement(calls.map(([path, value]) => ({ platform: "Compose", path, value, from })));

const alpha = (value) => ["androidx.compose.ui.draw.AlphaKt.alpha", value];
const scale = ["androidx.compose.ui.draw.ScaleKt.scale", { scale: v(1.5) }];
const layer = (values) => [LAYER + "ModifierKt.graphicsLayer", values];
const strategy = (name, more) => layer({ ...more, compositingStrategy: v(name) });
const block = (name, value) => [LAYER + "Scope." + name, value];
const DARKER = { filter: "lighting", multiply: [128, 128, 128, 255], add: [0, 0, 0, 255] };

const CASES = {
  "alpha 1": [alpha(1)],
  "alpha 0.999": [alpha(0.999)],
  "alpha 0.5": [alpha(0.5)],
  "layer alpha 1": [layer({ alpha: v(1) })],
  "layer alpha 0.5": [layer({ alpha: v(0.5) })],
  "layer Auto alpha 0.5": [strategy("Auto", { alpha: v(0.5) })],
  Offscreen: [strategy("Offscreen")],
  "Offscreen alpha 0.5": [strategy("Offscreen", { alpha: v(0.5) })],
  ModulateAlpha: [strategy("ModulateAlpha")],
  "ModulateAlpha alpha 0.5": [strategy("ModulateAlpha", { alpha: v(0.5) })],
  blendMode: [layer({ blendMode: v("Multiply") })],
  "scale alpha 0.5": [layer({ alpha: v(0.5), scaleX: v(1.5), scaleY: v(1.5) })],
  "scale outside alpha": [scale, alpha(0.5)],
};
const BLOCKS = {
  "layer alpha 1": [block("alpha", 1)],
  "layer alpha 0.5": [block("alpha", 0.5)],
  Offscreen: [block("compositingStrategy", "Offscreen")],
  "ModulateAlpha alpha 0.5": [block("alpha", 0.5), block("compositingStrategy", "ModulateAlpha")],
  blendMode: [block("blendMode", "Multiply")],
  "scale alpha 0.5": [block("scaleX", 1.5), block("alpha", 0.5), block("scaleY", 1.5)],
};

/** The part of the row from 20 to 100 that these declarations leave of the child. */
function painted({ style, unresolvedStyle }) {
  assert.deepEqual(unresolvedStyle, []);
  const value = (name) => style.find(({ property }) => property === name)?.value;
  const { clips } = value("clipShape") ?? { clips: [] };
  for (const { shape } of clips) assert.deepEqual(Object.values(shape.inset).map((side) => side.value), [0, 0, 0, 0]);
  const factor = value("transform")?.operations.reduce((product, one) => product * one.scale.x, 1) ?? 1;
  return (clips.length ? [40, 80] : [20, 100]).map((x) => 60 + (x - 60) * factor).map((x, end) => x - end);
}

for (const [form, cases] of Object.entries({ "a modifier": CASES, "a block": BLOCKS }))
  for (const [name, calls] of Object.entries(cases)) test(`the cut of ${name} in ${form} is that of Compose`, () => assert.deepEqual(painted(convert(...calls)), measured[name].row));

const written = (result) => result.style.map(({ property }) => property);

test("the shadow of the layer itself and the spread of a blur are not cut", () => {
  assert.equal(measured["layer shadow alpha 0.5"].row[0] < 40 && measured.renderEffect.row[0] < 40, true);
  const shadow = convert(layer({ alpha: v(0.5), shadowElevation: v(12, "px") }));
  assert.deepEqual(written(shadow).filter((name) => /^overflow|^clip/.test(name)), ["overflowX", "overflowY"]);
  assert.deepEqual(written(convert(layer({ alpha: v(0.5), renderEffect: v(4, "dp") }))), ["opacity", "filter", "overflowX", "overflowY"]);
  // A round layer has round corners in the model, but its picture is a rectangle.
  const round = convert(layer({ alpha: v(0.5), shadowElevation: v(12, "px"), shape: v("CircleShape") }));
  assert.deepEqual(round.unresolvedStyle, []);
  assert.equal(round.style.find(({ property }) => property === "overflowClipRadius").value.value, 0);
});

test("a color filter of a layer cuts too", () => {
  assert.deepEqual(measured.colorFilter.row, [40, 79]);
  assert.ok(written(convert(layer({ colorFilter: v(DARKER) }))).includes("clipShape"));
});

test("a layer that cuts to its shape needs no second cut", () => {
  const { style } = convert(layer({ alpha: v(0.5), clip: v(true), shape: v("CircleShape") }));
  assert.equal(style.find(({ property }) => property === "clipShape").value.clips.length, 1);
});

test("a cut outside a transform needs a node of its own", () => {
  assert.deepEqual(measured["alpha outside scale"].row, [40, 79]);
  const { style, unresolvedStyle } = convert(alpha(0.5), scale);
  assert.deepEqual(style.map(({ property }) => property), ["opacity", "transform"]);
  assert.match(unresolvedStyle[0].reason, /moves inside this clip/);
});

const spec = { type: "tween", arguments: { durationMillis: 1000, easing: "LinearEasing" } };
const appears = (type) => ({ motion: "transition", transition: { type, arguments: { animationSpec: spec } } });
const FADES = {
  fadeIn: appears("fadeIn"),
  scaleIn: { motion: "transition", transition: { type: "scaleIn", arguments: { animationSpec: spec, initialScale: 0.5 } } },
  Crossfade: { motion: "widget", type: "Crossfade", arguments: { animationSpec: spec } },
  alpha: { motion: "change", inputs: ["alpha"], spec },
};
const cutOf = (fact) => {
  const { animations, unresolved } = nativeMotion([{ platform: "Compose", from, ...fact }], { target: "card" });
  assert.deepEqual(unresolved, []);
  return animations.map(({ tracks }) => tracks.find(({ property }) => property === "clipShape")?.keyframes.map(({ offset, value }) => [offset, value !== undefined]));
};

for (const [name, fact] of Object.entries(FADES))
  test(`the cut while ${name} runs is that of Compose`, () => {
    // Without a cut the scaled child of 80 reaches from 30 to 89 half way.
    const isCut = name !== "scaleIn";
    assert.deepEqual(faded[name], { half: isCut ? [40, 79] : [30, 89], after: [20, 99] });
    assert.deepEqual(cutOf(fact)[0], isCut ? [[0, true], [1, true], [1, false]] : undefined);
  });

test("a layer that fades out stays cut, and one that is seen in between is whole there", () => {
  assert.deepEqual(cutOf(appears("fadeOut")), [[[0, true], [1, true]]]);
  const keyframes = { type: "keyframes", arguments: { durationMillis: 100, at: [{ at: 40, value: 1 }, { at: 60, value: 1 }] } };
  assert.deepEqual(cutOf({ motion: "animate", trigger: { kind: "change" }, input: "alpha", values: { from: 0, to: 0.5 }, spec: keyframes })[0], [[0, true], [0.4, true], [0.4, false], [0.6, false], [0.6, true], [1, true]]);
});
