// SwiftUI's mesh gradient as a paint (`GraphicsContext.Shading.meshGradient`, a
// `MeshGradient` as a view or a style):
//   { kind: mesh, width, height, points: [{ x, y }], colors, smoothsColors, background,
//     colorSpace: device | perceptual }
// with the points in the space of the paint, row by row. A point may carry its handles
// `leading`, `top`, `trailing` and `bottom` (`MeshGradient.BezierPoint`). Apple documents the
// patches, not how a color runs inside one. Measured on macOS 26
// (rules/controls/measured/swiftui-drawing.v1.json, within 3 of 255; a mesh of a few dozen points
// SwiftUI bends in fewer steps):
//
// - A patch is the Coons patch of its four sides: what the two pairs of sides give when each is
//   mixed linearly, less what the four corners give. The sides are cubics.
// - Without handles a side leaves its point along the bisector of the two steps that meet
//   there, as far as its own step is long, and straight along its step at the ends.
// - Colors run as the places do. Their sides are straight, or when the colors are smoothed (the
//   default) cubics whose slope at a point is the mean of the two steps beside it, and zero
//   where the steps turn and at the ends.
// - Components are premultiplied, in sRGB or, for `perceptual`, in the cube
//   roots of the cone responses from which Oklab makes its axes.
// - A patch whose four sides are straight is flat on each side of the line from its first
//   corner to its last.
//
// The model holds triangles, two for a flat patch whose colors have no twist and a grid of
// them for any other.
import { color as hexColor, fromCones, toCones } from "./color-values.mjs";

/** The steps a bent or smoothed patch is written in. Perceptual colors bend more in sRGB. */
const STEPS = { device: 12, perceptual: 24 };
const EPSILON = 1e-6;

const minus = (a, b) => a.map((value, at) => value - b[at]);
const plus = (a, b) => a.map((value, at) => value + b[at]);
const times = (a, by) => a.map((value) => value * by);
const long = (a) => Math.hypot(...a);
const along = (a) => (long(a) > 0 ? times(a, 1 / long(a)) : a);
const none = (a) => a.every((value) => Math.abs(value) < EPSILON);

/** The slope of one component at `at` of a smoothed run through `values`. */
function slope(values, at) {
  if (at === 0 || at === values.length - 1) return 0;
  const before = values[at] - values[at - 1];
  const after = values[at + 1] - values[at];
  return before * after <= 0 ? 0 : (before + after) / 2;
}

/** The slopes with which the side after `at` leaves and arrives, for a line of colors. */
const colorSlopes = (smooth) => (line, at) => {
  if (!smooth) return Array(2).fill(minus(line[at + 1], line[at]));
  const of = (end) =>
    line[end].map((_, part) =>
      slope(
        line.map((color) => color[part]),
        end,
      ),
    );
  return [of(at), of(at + 1)];
};

/** The same for a line of points. `ways` are the handles before and after each point. */
const pointSlopes = (line, at, ways) => {
  if (ways)
    return [times(minus(ways[at][1], line[at]), 3), times(minus(line[at + 1], ways[at + 1][0]), 3)];
  const step = minus(line[at + 1], line[at]);
  return [at, at + 1].map((point) => {
    if (point === 0 || point === line.length - 1) return step;
    const middle = plus(
      along(minus(line[point], line[point - 1])),
      along(minus(line[point + 1], line[point])),
    );
    return none(middle) ? step : times(along(middle), long(step));
  });
};

/** The cubic from `a` to `b` with these slopes at its ends. */
function cubic(a, b, [leaves, arrives], t) {
  const rise = t * t * (3 - 2 * t);
  return a.map(
    (value, at) =>
      value +
      rise * (b[at] - value) +
      t * (1 - t) * (1 - t) * leaves[at] -
      t * t * (1 - t) * arrives[at],
  );
}

/**
 * One value over a patch: `at(u, v)`, or `folded(u, v)` for two flat halves. The corners go from
 * the top left across, and the slopes of the sides are those of the top, bottom, left and right.
 */
function coons(corners, sides) {
  const [top, bottom, left, right] = sides;
  const [a, b, c, d] = corners;
  const mixed = (first, last, share) => plus(times(first, 1 - share), times(last, share));
  const straight = [
    [a, b, top],
    [c, d, bottom],
    [a, c, left],
    [b, d, right],
  ].every(([from, to, slopes]) => slopes.every((way) => none(minus(way, minus(to, from)))));
  return {
    straight,
    twist: !none(minus(plus(a, d), plus(b, c))),
    folded: (u, v) =>
      u > v
        ? plus(a, plus(times(minus(b, a), u), times(minus(d, b), v)))
        : plus(a, plus(times(minus(c, a), v), times(minus(d, c), u))),
    at: (u, v) =>
      minus(
        plus(
          mixed(cubic(a, b, top, u), cubic(c, d, bottom, u), v),
          mixed(cubic(a, c, left, v), cubic(b, d, right, v), u),
        ),
        mixed(mixed(a, b, u), mixed(c, d, u), v),
      ),
  };
}

/** The patches of a grid of values, row by row. */
function patches(values, { width, height }, slopes, handles) {
  const at = (column, row) => row * width + column;
  const line = (count, place) => Array.from({ length: count }, (_, step) => place(step));
  const side = (places, start, [before, after]) =>
    slopes(
      places.map((place) => values[place]),
      start,
      handles && places.map((place) => [handles[place][before], handles[place][after]]),
    );
  const patch = (column, row) => {
    const across = (y) =>
      side(
        line(width, (x) => at(x, y)),
        column,
        ["leading", "trailing"],
      );
    const down = (x) =>
      side(
        line(height, (y) => at(x, y)),
        row,
        ["top", "bottom"],
      );
    const corners = [
      at(column, row),
      at(column + 1, row),
      at(column, row + 1),
      at(column + 1, row + 1),
    ];
    const sides = [across(row), across(row + 1), down(column), down(column + 1)];
    return coons(
      corners.map((place) => values[place]),
      sides,
    );
  };
  return line(height - 1, (row) => line(width - 1, (column) => patch(column, row))).flat();
}

const components = (hex) => [1, 3, 5, 7].map((at) => parseInt(hex.slice(at, at + 2), 16) / 255);
const premultiplied = ([a, b, c, alpha]) => [a * alpha, b * alpha, c * alpha, alpha];
const straightened = ([a, b, c, alpha]) =>
  alpha > EPSILON ? [a / alpha, b / alpha, c / alpha, alpha] : [0, 0, 0, 0];
const shown = (parts) => hexColor(parts.map((part) => 255 * Math.min(1, Math.max(0, part))));

const pair = ({ x, y }) => [x, y];
const HANDLES = ["leading", "top", "trailing", "bottom"];

/** The mesh's parts as numbers, or the reason they are not known. */
function read({ width, height, points = [], colors = [], colorSpace }) {
  if (!(width > 1 && height > 1) || points.length !== width * height)
    return "a mesh gradient needs a point for each of its rows and columns";
  const inks = colors.map(hexColor);
  if (inks.length !== points.length || inks.some((ink) => !ink))
    return "a color of the mesh gradient was not recorded";
  const bent = points.some((point) => HANDLES.some((name) => point[name]));
  if (bent && !points.every((point) => HANDLES.every((name) => point[name])))
    return "a handle of the mesh gradient was not recorded";
  const perceptual = colorSpace === "perceptual";
  const inSpace = ([r, g, b, alpha]) =>
    premultiplied(perceptual ? [...toCones([r, g, b]), alpha] : [r, g, b, alpha]);
  const back = (mixed) => {
    const [a, b, c, alpha] = straightened(mixed);
    return shown(perceptual ? [...fromCones([a, b, c]), alpha] : [a, b, c, alpha]);
  };
  return {
    places: points.map(pair),
    inks: inks.map((ink) => inSpace(components(ink))),
    back,
    steps: perceptual ? STEPS.perceptual : STEPS.device,
    handles:
      bent &&
      points.map((point) => Object.fromEntries(HANDLES.map((name) => [name, pair(point[name])]))),
  };
}

const tidy = (value) => Number(value.toFixed(5)) + 0;

/** The model's paint source of a mesh gradient, or the reason there is none. */
export function meshSource(shader) {
  const known = read(shader);
  if (typeof known === "string") return known;
  const smooth = shader.smoothsColors !== false;
  const places = patches(known.places, shader, pointSlopes, known.handles);
  const inks = patches(known.inks, shader, colorSlopes(smooth));
  const mesh = { kind: "mesh", points: [], colors: [], triangles: [] };
  places.forEach((place, index) => {
    const ink = inks[index];
    const plain = known.steps === STEPS.device && place.straight && ink.straight && !ink.twist;
    const steps = plain ? 1 : known.steps;
    const placed = place.straight ? place.folded : place.at;
    const first = mesh.points.length;
    for (let row = 0; row <= steps; row++)
      for (let column = 0; column <= steps; column++) {
        const at = [column / steps, row / steps];
        mesh.points.push(placed(...at).map(tidy));
        mesh.colors.push(known.back(ink.at(...at)));
        if (row === steps || column === steps) continue;
        const corner = first + row * (steps + 1) + column;
        const below = corner + steps + 1;
        mesh.triangles.push([corner, corner + 1, below + 1], [corner, below + 1, below]);
      }
  });
  const background = hexColor(shader.background ?? [0, 0, 0, 0]);
  if (!background) return "the background of the mesh gradient was not recorded";
  if (background.endsWith("00")) return mesh;
  return {
    kind: "composite",
    destination: { kind: "color", color: background },
    source: mesh,
    blend: "source-over",
  };
}
