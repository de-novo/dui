// Flutter's rounded superellipse (`RSuperellipse`), whose curve its documentation does not
// give. Measured with `Path.addRSuperellipse` and `PathMetric.getTangentForOffset` in
// `flutter test` for half sizes of 1.05 to 10 radii (scripts/platforms/drawing-measures.mjs
// flutter, recorded in rules/controls/measured/flutter-drawing.v1.json):
//
//   - a corner's curve meets its diagonal where the round corner of the same radii does;
//   - toward each side it is a circle through that point, centered on the diagonal, that
//     runs over smoothly into a superellipse |x|ⁿ + |y|ⁿ = 1 around the middle of the side,
//     as far from the corner along both axes as that middle is;
//   - n depends only on the length from the middle to the corner in radii (EXPONENTS);
//   - a side between corners of different radii is divided in their proportion, unequal
//     radii of one corner stretch the curve, and radii that do not fit shrink together.
//
// These rules stay within 0.0025 of the radius of every measured outline.

import { sixDecimals } from "./rounding.mjs";

/** The superellipse's exponent by the length of a whole side of equal corners, in radii. */
const EXPONENTS = [
  [2, 2],
  [2.1, 2.19],
  [2.2, 2.348],
  [2.4, 2.631],
  [2.5, 2.76],
  [2.6, 2.88],
  [2.8, 3.11],
  [3, 3.361],
  [3.2, 3.653],
  [3.5, 4.058],
  [4, 4.847],
  [4.5, 5.617],
  [5, 6.4],
  [6, 7.972],
  [8, 10.966],
  [12, 17.023],
  [20, 29],
];
/** How far the round corner's diagonal point lies from both sides, in radii. */
const DIAGONAL = 1 - Math.SQRT1_2;
/** The cubics of one superellipse part; more change no outline by 1e-3 of its radius. */
const PIECES = 6;

export function exponent(sides) {
  const next = EXPONENTS.findIndex(([at], index) => index > 0 && at >= sides);
  const index = next < 0 ? EXPONENTS.length - 1 : next;
  const [[a, from], [b, to]] = [EXPONENTS[index - 1], EXPONENTS[index]];
  return from + ((sides - a) / (b - a)) * (to - from);
}

/** The point of the superellipse of size 1 at `x`, and the circle that touches it there. */
function touching(x, n) {
  const y = (1 - x ** n) ** (1 / n);
  const [nx, ny] = [x ** (n - 1), y ** (n - 1)];
  const center = x - ((y - x) / (ny - nx)) * nx;
  return {
    x,
    y,
    slope: -nx / ny,
    center,
    radius: Math.hypot(x - center, y - center),
  };
}

/** Where the superellipse runs over into the circle through `diagonal`. */
function junction(diagonal, n) {
  const misses = (x) => {
    const { center, radius } = touching(x, n);
    return radius - Math.SQRT2 * (diagonal - center);
  };
  // From the middle of the superellipse's corner outward to the first circle that fits.
  let [inner, outer] = [0.5 ** (1 / n) * 0.9999, undefined];
  const sign = Math.sign(misses(inner));
  for (let step = 399; step > 0 && outer === undefined; step -= 1) {
    const x = (0.5 ** (1 / n) * 0.9999 * step) / 400;
    if (Math.sign(misses(x)) === sign) inner = x;
    else outer = x;
  }
  if (outer === undefined) return undefined;
  for (let step = 0; step < 50; step += 1) {
    const middle = (inner + outer) / 2;
    if (Math.sign(misses(middle)) === sign) inner = middle;
    else outer = middle;
  }
  return touching(inner, n);
}

const cubic = (from, one, two, to) => [from, one, two, to];

/**
 * Half a corner of radius 1 with the middle of its side `half` away: cubics from that
 * middle to the diagonal, as distances [along the side, away from it] from the corner.
 */
export function halfCorner(half) {
  const inset = ([x, y]) => [half - x, half - y];
  const joined =
    half > 1.005 && junction((half - DIAGONAL) / half, exponent(2 * half));
  if (!joined) {
    const k = (4 / 3) * Math.tan(Math.PI / 16);
    const s = Math.SQRT1_2;
    const arc = cubic(
      [1, 0],
      [1 - k, 0],
      [1 - s + k * s, 1 - s - k * s],
      [1 - s, 1 - s],
    );
    return half > 1
      ? [cubic([half, 0], [half, 0], [1, 0], [1, 0]), arc]
      : [arc];
  }
  const n = exponent(2 * half);
  const on = (x) => ({
    x,
    y: (1 - x ** n) ** (1 / n),
    slope: touching(x, n).slope,
  });
  // Evenly spaced in the logarithm of the distance to the corner, where the curve bends.
  const places = Array.from({ length: PIECES + 1 }, (_, at) =>
    at === 0
      ? { x: 0, y: 1, slope: 0 }
      : on(1 - (1 - joined.x) ** (at / PIECES)),
  );
  const curves = places.slice(1).map((to, at) => {
    const from = places[at];
    const third = (to.x - from.x) / 3;
    return cubic(
      [from.x, from.y],
      [from.x + third, from.y + third * from.slope],
      [to.x - third, to.y - third * to.slope],
      [to.x, to.y],
    );
  });
  const { center, radius } = joined;
  const start = Math.atan2(joined.y - center, joined.x - center);
  const k = (4 / 3) * Math.tan((start - Math.PI / 4) / 4) * radius;
  const end = center + radius * Math.SQRT1_2;
  curves.push(
    cubic(
      [joined.x, joined.y],
      [joined.x + k * Math.sin(start), joined.y - k * Math.cos(start)],
      [end - k * Math.SQRT1_2, end + k * Math.SQRT1_2],
      [end, end],
    ),
  );
  return curves.map((points) =>
    points.map(([x, y]) => inset([x * half, y * half])),
  );
}

/** The share of a side of `length` that belongs to the first of two corners. */
const share = (length, first, second) =>
  first + second > 0 ? (length * first) / (first + second) : length / 2;

/** The outline as model path segments; `radii` as roundedCorners gives them. */
export function superellipseSegments({ left, top, right, bottom }, radii) {
  const [width, height] = [right - left, bottom - top];
  const [tl, tr, br, bl] = radii;
  const sides = [
    [share(width, tl.x, tr.x), share(height, tl.y, bl.y)],
    [share(width, tr.x, tl.x), share(height, tr.y, br.y)],
    [share(width, br.x, bl.x), share(height, br.y, tr.y)],
    [share(width, bl.x, br.x), share(height, bl.y, tl.y)],
  ];
  const corners = [
    { x: left, y: top, dx: 1, dy: 1 },
    { x: right, y: top, dx: -1, dy: 1 },
    { x: right, y: bottom, dx: -1, dy: -1 },
    { x: left, y: bottom, dx: 1, dy: -1 },
  ];
  const segments = [{ kind: "move", x: left + sides[0][0], y: top }];
  for (const at of [1, 2, 3, 0]) {
    const [corner, radius, [along, down]] = [corners[at], radii[at], sides[at]];
    const place = ([x, y]) => [
      corner.x + corner.dx * x * radius.x,
      corner.y + corner.dy * y * radius.y,
    ];
    if (!(radius.x > 0 && radius.y > 0)) {
      segments.push({ kind: "line", x: corner.x, y: corner.y });
      continue;
    }
    const across = halfCorner(along / radius.x).map((c) => c.map(place));
    const upright = halfCorner(down / radius.y).map((c) =>
      c.map(([a, b]) => place([b, a])),
    );
    const back = (curves) => curves.map((c) => c.toReversed()).toReversed();
    // Clockwise, the top right and bottom left corners start on their horizontal sides.
    const curves =
      at % 2 === 1
        ? [...across, ...back(upright)]
        : [...upright, ...back(across)];
    segments.push({ kind: "line", x: curves[0][0][0], y: curves[0][0][1] });
    for (const [, one, two, to] of curves)
      segments.push({
        kind: "cubic",
        x1: one[0],
        y1: one[1],
        x2: two[0],
        y2: two[1],
        x: to[0],
        y: to[1],
      });
  }
  const rounded = segments.map(({ kind, ...at }) => ({
    kind,
    ...Object.fromEntries(
      Object.entries(at).map(([name, value]) => [name, sixDecimals(value)]),
    ),
  }));
  return [...rounded, { kind: "close" }];
}
