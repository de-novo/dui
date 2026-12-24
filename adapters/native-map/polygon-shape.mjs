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
//
// `circle`, `regularPolygon`, `star` and `pillStar` are inscribed in the smaller side of the laid-out
// box, so all but the circle need the `size` of the fact. So do `transforms`, what
// `PolygonShape.transform { … }` does in turn.
//
// `{shape: "MaterialShapes", polygon: "Arrow", startAngle}` is `MaterialShapes.Arrow.toShape(startAngle)`.
//
// A circular corner is the arc of its radius that touches both sides. Where the arcs of two
// neighbours are longer than the side between them, both shrink by the same share.
import { givenOutline } from "./given-outline.mjs";
import { hasOnly } from "./native-shapes.mjs";
import { namedOutline } from "./material-shapes.mjs";
import { boundsOf, moved, scaledToFit } from "./outline-moves.mjs";
import { cornerRadius, factoryPolygon } from "./polygon-vertices.mjs";
import { pathShapeSegments } from "./vector-outline.mjs";

const PHYSICAL = ["topLeft", "topRight", "bottomRight", "bottomLeft"];
const RELATIVE = ["topStart", "topEnd", "bottomEnd", "bottomStart"];
const RECTANGLES = {
  rectangle: { shape: "RoundedCornerShape", names: RELATIVE },
  absoluteRectangle: { shape: "AbsoluteRoundedCornerShape", names: PHYSICAL },
};
const MAX_VERTICES = 256;

// The radius of a circular corner of a rectangle, or undefined.
function circularRadius(rounding) {
  if (rounding === "Unrounded") return { value: 0, unit: "dp" };
  if (!hasOnly(rounding, ["radius", "smoothing"]) || (rounding.smoothing ?? 0) !== 0) return;
  const { radius } = rounding;
  // A share counts from the smaller side of the rectangle, as a percentage of a corner shape does.
  if (hasOnly(radius, ["value", "unit"]) && radius.unit === "fraction" && radius.value >= 0)
    return { value: radius.value * 100, unit: "percent" };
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

/** The curves that round a corner: one, as the library has it, or its two halves, where an outline starts. */
function cornerCurves(here, { back, on, half, cut }, isHalved) {
  if (cut < 1e-9) return { from: here, curves: [] };
  const radius = cut * Math.tan(half);
  const [from, to] = [back, on].map((side) => ({ x: here.x + side.x * cut, y: here.y + side.y * cut }));
  const reach = radius / Math.sin(half) / Math.hypot(back.x + on.x, back.y + on.y);
  const center = { x: here.x + (back.x + on.x) * reach, y: here.y + (back.y + on.y) * reach };
  const start = Math.atan2(from.y - center.y, from.x - center.x);
  const turn = Math.atan2(to.y - center.y, to.x - center.x) - start;
  const sweep = (turn - 2 * Math.PI * Math.round(turn / (2 * Math.PI))) / (isHalved ? 2 : 1);
  const handle = (4 / 3) * Math.tan(sweep / 4) * radius;
  const curve = (at) => {
    const [[c1, s1], [c2, s2]] = [at, at + sweep].map((angle) => [Math.cos(angle), Math.sin(angle)]);
    const place = (c, s, along) => [center.x + radius * c - along * s, center.y + radius * s + along * c];
    const [[x1, y1], [x2, y2], [x, y]] = [place(c1, s1, handle), place(c2, s2, -handle), place(c2, s2, 0)];
    return { kind: "cubic", x1, y1, x2, y2, x, y };
  };
  return { from, curves: isHalved ? [curve(start), curve(start + sweep)] : [curve(start)] };
}

/** The corner at `at`: the directions of its two sides, half its angle and how much its arc takes of each side. */
function cornerAt(vertices, at, radius) {
  const [before, here, after] = [-1, 0, 1].map((by) => vertices[(at + by + vertices.length) % vertices.length]);
  const toward = (point) => {
    const length = Math.hypot(point.x - here.x, point.y - here.y);
    return { x: (point.x - here.x) / length, y: (point.y - here.y) / length };
  };
  const [back, on] = [toward(before), toward(after)];
  const half = Math.acos(Math.min(1, Math.max(-1, back.x * on.x + back.y * on.y))) / 2;
  // A straight run or a corner without a radius has no arc.
  const isStraight = Math.hypot(back.x + on.x, back.y + on.y) < 1e-9;
  return { back, on, half, cut: radius === 0 || isStraight ? 0 : radius / Math.tan(half) };
}

/** The outline of a polygon with round corners, as segments of a path. The library halves the curve
 * it starts with, which counts for what fits the outline into a box. */
function roundedPolygon({ vertices, radii }, isHalved) {
  const corners = vertices.map((_, at) => cornerAt(vertices, at, radii[at]));
  const share = corners.map(({ cut }, at) => {
    const next = (at + 1) % vertices.length;
    const side = Math.hypot(vertices[next].x - vertices[at].x, vertices[next].y - vertices[at].y);
    return Math.min(1, side / (cut + corners[next].cut || side));
  });
  const rounded = corners.map((corner, at) => {
    const cut = corner.cut * Math.min(share[at], share[(at + share.length - 1) % share.length]);
    return cornerCurves(vertices[at], { ...corner, cut }, isHalved && at === 0);
  });
  const segments = rounded.flatMap(({ from, curves }, at) => [{ kind: at === 0 ? "move" : "line", x: from.x, y: from.y }, ...curves]);
  return [...segments, { kind: "close" }];
}

const FACTORIES = ["circle", "regularPolygon", "star", "pillStar"];
const isSize = (size) => hasOnly(size, ["width", "height"]) && size.width > 0 && size.height > 0;

/** The outline of literal vertices. A share of a corner counts from the smaller side of their bounds. */
function geometryOutline(geometry) {
  if (!hasOnly(geometry, ["vertices", "rounding", "perVertexRounding"])) return;
  const { vertices, rounding = "Unrounded", perVertexRounding } = geometry;
  if (!Array.isArray(vertices) || vertices.length < 3 || vertices.length > MAX_VERTICES) return;
  const finite = (v) => hasOnly(v, ["x", "y"]) && Number.isFinite(v.x) && Number.isFinite(v.y);
  if (!vertices.every(finite)) return;
  const own = perVertexRounding ?? vertices.map(() => rounding);
  if (!Array.isArray(own) || own.length !== vertices.length) return;
  const { left, top, right, bottom } = boundsOf(vertices.map(({ x, y }) => ({ kind: "line", x, y })));
  const radii = own.map((one) => cornerRadius(one, Math.min(right - left, bottom - top)));
  if (!radii.includes(undefined)) return { vertices, radii };
}

function circleOutline(size) {
  const radius = Math.min(size.width, size.height) / 2;
  const [cx, cy] = [size.width / 2, size.height / 2];
  const arc = { kind: "arc", cx, cy, rx: radius, ry: radius, rotation: 0, start: 0, end: 2 * Math.PI, counterclockwise: false };
  return pathShapeSegments([{ kind: "move", x: cx + radius, y: cy }, arc, { kind: "close" }]);
}

/** Segments as shares of a box, so that the outline follows the box it is drawn against. */
export const shares = (segments, { width, height }) =>
  segments.map(({ kind, ...numbers }) => {
    const share = ([name, value]) => [name, { value: Math.round((value / (name.startsWith("x") ? width : height)) * 1e8) / 1e6, unit: "percent" }];
    return { kind, ...Object.fromEntries(Object.entries(numbers).map(share)) };
  });

/** The clip shape of a polygon that is no rectangle and no pill, or undefined. */
export function polygonPoints(value, size, direction) {
  // What `transform` makes of a polygon keeps what the polygon says.
  if (value?.transformed) value = { ...value.transformed, transforms: value.transforms };
  if (value?.shape === "MaterialShapes") {
    const segments = hasOnly(value, ["shape", "polygon", "startAngle"]) && namedOutline(value.polygon, value.startAngle);
    return segments ? { boxPath: { segments: shares(segments, { width: 1, height: 1 }) } } : undefined;
  }
  // What the code of an app returned for the laid-out size.
  if (value?.shape === "Outline") return givenOutline(value.outline)?.clips?.[0].shape;
  if (value?.shape !== "PolygonShape") return;
  const { factory, geometry, transforms = [] } = value;
  if (!Array.isArray(transforms)) return;
  if (factory === "circle" && !transforms.length) return { circle: { radius: "closestSide" } };
  if (transforms.length && !isSize(size)) return;
  const polygon = geometry ? geometryOutline(geometry) : isSize(size) && FACTORIES.includes(factory) && factory !== "circle" ? factoryPolygon(value, size) : undefined;
  if (!polygon && !(factory === "circle" && isSize(size))) return;
  if (geometry && !transforms.length && polygon.radii.every((radius) => radius === 0))
    return { polygon: { points: polygon.vertices.map((v) => ({ x: pixels(v.x), y: pixels(v.y) })) } };
  const outline = polygon ? roundedPolygon(polygon, transforms.length > 0) : circleOutline(size);
  const segments = transforms.reduce((found, one) => found && (one?.scaleToFit ? scaledToFit(found, one.scaleToFit, size, direction) : moved(found, one, size)), outline);
  if (!segments) return;
  return geometry && !transforms.length ? { path: { segments } } : { boxPath: { segments: shares(segments, size) } };
}

/** Why a polygon without the laid-out size has no outline. */
export const needsSize = (value, size) =>
  !isSize(size) && (Boolean(value?.transformed) || (value?.shape === "PolygonShape" && FACTORIES.slice(1).includes(value.factory)));
