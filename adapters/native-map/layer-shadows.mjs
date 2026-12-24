// The shadow of a Compose graphics layer that fades. The layer fades its content as one picture,
// and its shadow by itself below that picture. The outline that casts the shadow is as opaque as
// the layer too, so the opacity counts twice for the shadow, and it fills the whole box.
// https://android.googlesource.com/platform/frameworks/support/+/refs/heads/androidx-main/compose/ui/ui-graphics/src/androidMain/kotlin/androidx/compose/ui/graphics/layer/AndroidGraphicsLayer.android.kt
import { layersOf } from "./layer-cuts.mjs";
import { faded } from "./motion-colors.mjs";

const COLORS = ["elevationAmbientColor", "elevationSpotColor"];
const BLACK = "#000000";
const keyword = (value) => ({ kind: "keyword", value });

/** The declarations that a layer with these values needs besides its own. */
function shadowOf({ opacity, elevation, opacityCompositing, ...values }) {
  if (opacity?.kind !== "number" || opacity.value >= 1 || !(elevation?.value > 0)) return [];
  const colors = COLORS.map((name) => [name, { kind: "color", value: faded(values[name]?.value ?? BLACK, opacity.value, "color") }]);
  const apart = opacityCompositing?.value === "per-draw" ? [] : [["opacityCompositing", keyword("shadow-apart")]];
  return [...colors, ["elevationUnderBox", keyword("whole")], ...apart];
}

/** The results with the shadow of each faded layer after the values of the layer. */
export function withLayerShadows(results) {
  const added = new Map();
  for (const layer of layersOf(results)) {
    const last = layer.at(-1);
    const values = Object.fromEntries(layer.map(({ style }) => [style.property, style.value]));
    added.set(last, shadowOf(values).map(([property, value]) => ({ ...last, style: { ...last.style, property, value } })));
  }
  return results.flatMap((result) => [result, ...(added.get(result) ?? [])]);
}
