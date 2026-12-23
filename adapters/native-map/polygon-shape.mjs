// Compose `androidx.compose.foundation.shape.PolygonShape` values, in the forms whose outline
// the API reference fixes without the laid-out size. The named-value calls build them.
//
// `{shape: "PolygonShape", factory, corners | smoothing}` is a companion factory:
// - `rectangle` ("filling the layout bounds") with `corners` keyed topStart, topEnd,
//   bottomEnd and bottomStart, which "mirror automatically in LayoutDirection.Rtl";
// - `absoluteRectangle` with corners keyed topLeft, topRight, bottomRight and bottomLeft,
//   which "do not mirror";
// - `pill` ("rounded ends along the shorter container sides") with its `smoothing`, where
//   `0f` "keeps a purely circular arc".
// A corner is a `CornerRounding`: `"Unrounded"` ("a rounding radius of zero") or
// `{radius, smoothing}` from `CornerRounding.dp`. Only `smoothing` 0 "rounds the corner with
// a circular arc"; larger values add flanking curves the model has no form for.
//
// `{shape: "PolygonShape", geometry: {vertices, rounding}}` is `PolygonShape { polygon(...) }`
// with literal vertices "in layout pixels ((0f, 0f) at the top-left to (size.width,
// size.height) at the bottom-right)". Unrounded, that is a `polygon()` in pixels.
import { hasOnly } from "./native-shapes.mjs";

const PHYSICAL = ["topLeft", "topRight", "bottomRight", "bottomLeft"];
const RELATIVE = ["topStart", "topEnd", "bottomEnd", "bottomStart"];
const RECTANGLES = {
  rectangle: { shape: "RoundedCornerShape", names: RELATIVE },
  absoluteRectangle: { shape: "AbsoluteRoundedCornerShape", names: PHYSICAL },
};
const MAX_VERTICES = 256;

// The radius of a circular corner, or undefined.
function circularRadius(rounding) {
  if (rounding === "Unrounded") return { value: 0, unit: "dp" };
  if (!hasOnly(rounding, ["radius", "smoothing"]) || (rounding.smoothing ?? 0) !== 0) return;
  const { radius } = rounding;
  if (!hasOnly(radius, ["value", "unit"]) || radius.unit !== "dp") return;
  return Number.isFinite(radius.value) && radius.value >= 0
    ? { value: radius.value, unit: "dp" }
    : undefined;
}

/** The corner shape a rectangle or pill `PolygonShape` draws, or undefined. */
export function polygonCorners(value) {
  if (value?.shape !== "PolygonShape") return;
  if (value.factory === "pill")
    return hasOnly(value, ["shape", "factory", "smoothing"]) && (value.smoothing ?? 0) === 0
      ? { shape: "RoundedCornerShape", corners: 50 }
      : undefined;
  const rectangle = RECTANGLES[value.factory];
  if (!rectangle || !hasOnly(value, ["shape", "factory", "corners"])) return;
  if (!hasOnly(value.corners, rectangle.names)) return;
  const corners = {};
  for (const name of rectangle.names) {
    const radius = circularRadius(value.corners[name] ?? "Unrounded");
    if (!radius) return;
    corners[name] = radius;
  }
  return { shape: rectangle.shape, corners };
}

const pixels = (n) => ({ value: n, unit: "px" });

/** A `polygon()` clip shape for literal unrounded vertices, or undefined. */
export function polygonPoints(value) {
  if (value?.shape !== "PolygonShape" || !hasOnly(value, ["shape", "geometry"])) return;
  const { geometry } = value;
  if (!hasOnly(geometry, ["vertices", "rounding"])) return;
  if ((geometry.rounding ?? "Unrounded") !== "Unrounded") return;
  const { vertices } = geometry;
  if (!Array.isArray(vertices) || vertices.length < 3 || vertices.length > MAX_VERTICES) return;
  const finite = (v) => hasOnly(v, ["x", "y"]) && Number.isFinite(v.x) && Number.isFinite(v.y);
  if (!vertices.every(finite)) return;
  return {
    polygon: {
      points: vertices.map((v) => ({ x: pixels(v.x), y: pixels(v.y) })),
    },
  };
}
