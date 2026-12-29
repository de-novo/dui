// The shadow of a Compose layer that fades: by the public source of the layer its outline takes
// the opacity as well, and the Android host shows that a view's shadow lies below its picture
// (`faded-picture-*` in fixtures/native-motion/android.json).
import assert from "node:assert/strict";
import test from "node:test";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";

const from = { syntax: "modifier", text: "sample", location: { file: "a.kt", line: 1, column: 1, start: 0, end: 6 } };
const LAYER = "androidx.compose.ui.graphics.GraphicsLayer";
const HIGH = { value: 8, unit: "dp" };
const RED = [255, 0, 0, 255];

function shadow(...calls) {
  const { style, unresolvedStyle } = convertElement(calls.map(([path, value, unit]) => ({ platform: "Compose", path, value, unit, from })));
  assert.deepEqual(unresolvedStyle, []);
  const last = (name) => style.findLast(({ property }) => property === name)?.value.value;
  return [last("elevationAmbientColor"), last("elevationSpotColor"), last("elevationUnderBox"), last("opacityCompositing")];
}
const layer = (values) => [LAYER + "ModifierKt.graphicsLayer", Object.fromEntries(Object.entries(values).map(([name, value]) => [name, value.unit ? value : { value }]))];
const block = (name, value, unit) => [LAYER + "Scope." + name, value, unit];

test("the shadow of a faded layer fades twice, below the picture of the layer", () => {
  const faded = ["#00000080", "#00000080", "whole", "shadow-apart"];
  assert.deepEqual(shadow(layer({ alpha: 0.5, shadowElevation: HIGH })), faded);
  assert.deepEqual(shadow(block("alpha", 0.5), block("shadowElevation", 8, "dp")), faded);
  assert.deepEqual(shadow(layer({ alpha: 0.5, shadowElevation: HIGH, spotShadowColor: RED })), ["#00000080", "#ff000080", "whole", "shadow-apart"]);
  assert.deepEqual(shadow(layer({ alpha: 0.5, shadowElevation: HIGH, compositingStrategy: "ModulateAlpha" })), ["#00000080", "#00000080", "whole", "per-draw"]);
});

test("a layer that is opaque, flat or inside another one keeps its shadow", () => {
  const none = [undefined, undefined, undefined, undefined];
  assert.deepEqual(shadow(layer({ alpha: 1, shadowElevation: HIGH })), none);
  assert.deepEqual(shadow(layer({ alpha: 0.5, shadowElevation: { value: 0, unit: "dp" } })), none);
  const outer = ["androidx.compose.ui.draw.AlphaKt.alpha", 0.5];
  assert.deepEqual(shadow(outer, ["androidx.compose.ui.draw.ShadowKt.shadow", { elevation: HIGH }]), none);
});
