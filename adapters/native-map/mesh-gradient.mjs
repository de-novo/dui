// SwiftUI's `MeshGradient` as the model's mesh gradient: a style, a view of its own, or a
// shading of a `GraphicsContext`. The value is
//   { width, height, points, colors, smoothsColors, background, colorSpace }
// with the points row by row and `colorSpace` `device` or `perceptual`. A point may carry its
// handles `leading`, `top`, `trailing` and `bottom` (`MeshGradient.BezierPoint`), which are
// places as the point is. Apple documents the patches, not how a color runs inside one.
// Measured on macOS 26 (rules/controls/measured/swiftui-drawing.v1.json, within 3 of 255; a mesh
// of a few dozen points SwiftUI bends in fewer steps):
//
// - A patch is the mix of its four sides, and flat halves when they are straight. This is the
//   model's patch `sides`, and the colors run through it as the places do.
// - Without handles a side leaves its point along the bisector of the two steps that meet
//   there, as far as its own step is long, and straight along its step at the ends.
// - Smoothed colors, the default, are the model's `smoothLevel`.
// - `perceptual` mixes in Oklab.
import { color as hexColor } from "./color-values.mjs";

const EPSILON = 1e-6;
const minus = (a, b) => a.map((value, at) => value - b[at]);
const plus = (a, b) => a.map((value, at) => value + b[at]);
const times = (a, by) => a.map((value) => value * by);
const along = (a) => (Math.hypot(...a) > 0 ? times(a, 1 / Math.hypot(...a)) : a);
const none = (a) => a.every((value) => Math.abs(value) < EPSILON);
const tidy = (value) => Number(value.toFixed(6)) + 0;
const place = ([x, y]) => ({ x: tidy(x), y: tidy(y) });
const pair = ({ x, y }) => [x, y];

/** The model's name of a handle, SwiftUI's, and the way to the neighbor there. */
const SIDES = [
  ["left", "leading", -1, 0],
  ["top", "top", 0, -1],
  ["right", "trailing", 1, 0],
  ["bottom", "bottom", 0, 1],
];
const HANDLES = SIDES.map(([, name]) => name);

/** The handle of a point towards a neighbor, or undefined for a straight side. */
function bisector(here, next, opposite) {
  if (!next || !opposite) return;
  const step = minus(next, here);
  const way = plus(along(minus(here, opposite)), along(step));
  if (none(way)) return;
  const handle = times(along(way), Math.hypot(...step) / 3);
  return none(minus(handle, times(step, 1 / 3))) ? undefined : handle;
}

const COUNT = "a mesh gradient needs a point for each of its rows and columns";
const COLOR = "a color of the mesh gradient was not recorded";
const HANDLE = "a handle of the mesh gradient was not recorded";

/**
 * The model's mesh gradient, or the reason there is none. Its points are shares of `area`,
 * `[x, y, width, height]` in the space of the given ones.
 */
function gradientIn([left, top, across, down], given) {
  const { width, height, points = [], colors = [], smoothsColors, colorSpace } = given;
  if (!(width > 1 && height > 1) || points.length !== width * height) return COUNT;
  const inks = colors.map(hexColor);
  if (inks.length !== points.length || inks.some((ink) => !ink)) return COLOR;
  const bent = points.some((point) => HANDLES.some((name) => point[name]));
  if (bent && !points.every((point) => HANDLES.every((name) => point[name]))) return HANDLE;
  const shares = ([x, y]) => [x / across, y / down];
  const at = (column, row) =>
    column >= 0 && column < width && row >= 0 && row < height
      ? pair(points[row * width + column])
      : undefined;
  const placed = points.map((point, index) => {
    const [column, row] = [index % width, Math.floor(index / width)];
    const here = pair(point);
    const handles = SIDES.map(([name, own, x, y]) => {
      const next = at(column + x, row + y);
      const handle = bent
        ? next && minus(pair(point[own]), here)
        : bisector(here, next, at(column - x, row - y));
      return [name, handle && place(shares(handle))];
    });
    return {
      ...place(shares(minus(here, [left, top]))),
      color: inks[index],
      ...Object.fromEntries(handles.filter(([, handle]) => handle)),
    };
  });
  return {
    columns: width - 1,
    rows: height - 1,
    points: placed,
    ...(smoothsColors !== false && { curve: "smoothLevel" }),
    patch: "sides",
    ...(colorSpace === "perceptual" && { interpolation: { space: "oklab" } }),
  };
}

/** The color behind a mesh, undefined for a clear one, or the reason it is not known. */
function behind({ background }) {
  const color = hexColor(background ?? [0, 0, 0, 0]);
  if (!color) return { reason: "the background of the mesh gradient was not recorded" };
  return { color: color.endsWith("00") ? undefined : color };
}

/** The fill layers of a mesh with its points in shares of the box, or the reason. */
export function meshLayers(given) {
  const gradient = gradientIn([0, 0, 1, 1], given);
  const { reason, color } = behind(given);
  if (reason || typeof gradient === "string") return reason ?? gradient;
  const under = color ? [{ paint: { kind: "solid", color } }] : [];
  const mesh = { paint: { kind: "meshGradient", ...gradient } };
  return { kind: "fillLayers", layers: [...under, mesh] };
}

/** The rectangle around the points, whose sides are 1 where the points have no extent. */
function around(points) {
  const [xs, ys] = [points.map(({ x }) => x), points.map(({ y }) => y)];
  const [x, y] = [Math.min(...xs), Math.min(...ys)];
  return [x, y, Math.max(...xs) - x || 1, Math.max(...ys) - y || 1];
}

/** The paint source of a mesh with its points in the space of a drawing, or the reason. */
export function meshSource(shader) {
  const area = around(shader.points?.length ? shader.points : [{ x: 0, y: 0 }]);
  const gradient = gradientIn(area, shader);
  const { reason, color } = behind(shader);
  if (reason || typeof gradient === "string") return reason ?? gradient;
  const [x, y, width, height] = area;
  const mesh = { kind: "meshGradient", x, y, width, height, gradient };
  if (!color) return mesh;
  return {
    kind: "composite",
    destination: { kind: "color", color },
    source: mesh,
    blend: "source-over",
  };
}

const CONTROL_POINTS = {
  leading: "leadingControlPoint",
  top: "topControlPoint",
  trailing: "trailingControlPoint",
  bottom: "bottomControlPoint",
};
const argumentsOf = (value) => value?.arguments ?? value;
const point = (value) => (Array.isArray(value) ? { x: value[0], y: value[1] } : value);

/** A `BezierPoint` with its handles, which stay on the point when they are not given. */
function bezier(value) {
  const given = argumentsOf(value);
  const own = point(given.position);
  const handles = Object.entries(CONTROL_POINTS).map(([name, label]) => [
    name,
    point(given[label] ?? own),
  ]);
  return { ...own, ...Object.fromEntries(handles) };
}

/**
 * The points of a mesh by the ways to give them: `points`, `bezierPoints`, or `locations`,
 * which holds either (`MeshGradient.Locations`).
 */
export function meshPoints({ points, bezierPoints, locations }) {
  const held = argumentsOf(locations) ?? {};
  const curves = bezierPoints ?? held.bezierPoints;
  return curves ? curves.map(bezier) : (points ?? held.points)?.map(point);
}

/** The fill layers of a mesh as a view, or undefined when a part of it is not known. */
export function meshView(given) {
  const points = meshPoints(given);
  const colors = given.colors ?? given.resolvedColors;
  if (!points || !colors) return;
  const layers = meshLayers({ ...given, points, colors });
  return typeof layers === "string" ? undefined : layers;
}
