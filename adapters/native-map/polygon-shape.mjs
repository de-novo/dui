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
// `{shape: "PolygonShape", geometry: {vertices, rounding, perVertexRounding}}` is `PolygonShape { polygon(...) }`
// with literal vertices "in layout pixels ((0f, 0f) at the top-left to (size.width,
// size.height) at the bottom-right)". Unrounded, that is a `polygon()` in pixels.
// A circular corner is the arc of its radius that touches both sides; a path holds it as long as
// the arcs of two neighbours leave room on the side between them.
import { hasOnly } from "./native-shapes.mjs";
import { pathShapeSegments } from "./vector-outline.mjs";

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

/** The two ends, the center and the angles of the arc that rounds the corner at `at`. */
function cornerArc(vertices, at, radius) {
  const [before, here, after] = [-1, 0, 1].map((by) => vertices[(at + by + vertices.length) % vertices.length]);
  const toward = (point) => {
    const length = Math.hypot(point.x - here.x, point.y - here.y);
    return { x: (point.x - here.x) / length, y: (point.y - here.y) / length };
  };
  const [back, on] = [toward(before), toward(after)];
  const half = Math.acos(Math.min(1, Math.max(-1, back.x * on.x + back.y * on.y))) / 2;
  const middle = Math.hypot(back.x + on.x, back.y + on.y);
  // A straight run or a corner without a radius has no arc.
  if (radius === 0 || middle < 1e-9) return { cut: 0, from: here };
  const cut = radius / Math.tan(half);
  const [from, to] = [back, on].map((side) => ({ x: here.x + side.x * cut, y: here.y + side.y * cut }));
  const reach = radius / Math.sin(half) / middle;
  const center = { x: here.x + (back.x + on.x) * reach, y: here.y + (back.y + on.y) * reach };
  const start = Math.atan2(from.y - center.y, from.x - center.x);
  const turn = Math.atan2(to.y - center.y, to.x - center.x) - start;
  const sweep = turn - 2 * Math.PI * Math.round(turn / (2 * Math.PI));
  const arc = { kind: "arc", cx: center.x, cy: center.y, rx: radius, ry: radius, rotation: 0, start, end: start + sweep, counterclockwise: sweep < 0 };
  return { cut, from, arc };
}

function roundedPolygon(vertices, radii) {
  const arcs = vertices.map((_, at) => cornerArc(vertices, at, radii[at]));
  const room = arcs.every(({ cut }, at) => {
    const [one, other] = [vertices[at], vertices[(at + 1) % vertices.length]];
    return cut + arcs[(at + 1) % arcs.length].cut <= Math.hypot(other.x - one.x, other.y - one.y) + 1e-9;
  });
  if (!room) return;
  const segments = arcs.flatMap(({ from, arc }, at) => [
    { kind: at === 0 ? "move" : "line", x: from.x, y: from.y },
    ...(arc ? [arc] : []),
  ]);
  return { path: { segments: pathShapeSegments([...segments, { kind: "close" }]) } };
}

/** The clip shape of literal vertices, a `polygon()` or a path with round corners. */
export function polygonPoints(value) {
  if (value?.shape !== "PolygonShape" || !hasOnly(value, ["shape", "geometry"])) return;
  const { geometry } = value;
  if (!hasOnly(geometry, ["vertices", "rounding", "perVertexRounding"])) return;
  const { vertices, rounding = "Unrounded", perVertexRounding } = geometry;
  if (!Array.isArray(vertices) || vertices.length < 3 || vertices.length > MAX_VERTICES) return;
  const finite = (v) => hasOnly(v, ["x", "y"]) && Number.isFinite(v.x) && Number.isFinite(v.y);
  if (!vertices.every(finite)) return;
  const own = perVertexRounding ?? vertices.map(() => rounding);
  if (!Array.isArray(own) || own.length !== vertices.length) return;
  const radii = own.map(circularRadius);
  if (radii.includes(undefined)) return;
  if (radii.some((radius) => radius.value > 0)) return roundedPolygon(vertices, radii.map((radius) => radius.value));
  return {
    polygon: {
      points: vertices.map((v) => ({ x: pixels(v.x), y: pixels(v.y) })),
    },
  };
}
