// Smooth curves through given points as the Bézier curves of the model (source model §9).
import { gap } from "./motion-table.mjs";

/** Where a cubic starts and ends decides its Bézier form: each inner control point lies a
 * third of the tangent away from its end. */
const THIRD = 1 / 3;

const minus = (a, b) => [a[0] - b[0], a[1] - b[1]];

/** The tangents of a centripetal Catmull-Rom segment from `b` to `c`: the knots lie as far
 * apart as the square root of the distance between the points. */
function centripetalTangents([a, b, c, d], tension) {
  const knot = (from, to) => Math.sqrt(Math.hypot(...minus(to, from)));
  const [before, here, after] = [knot(a, b), knot(b, c), knot(c, d)];
  const tangent = (axis, [p, q, r], first, second) =>
    ((q[axis] - p[axis]) / first - (r[axis] - p[axis]) / (first + second) + (r[axis] - q[axis]) / second) * here * (1 - tension);
  return [0, 1].map((axis) => [tangent(axis, [a, b, c], before, here), tangent(axis, [b, c, d], here, after)]);
}

/** The curve from (0, 0) to (1, 1) through `points`. The ends go on straight. */
export function catmullRom(points, tension) {
  const inner = [[0, 0], ...points, [1, 1]];
  const mirrored = (end, next) => minus([2 * end[0], 2 * end[1]], next);
  const all = [mirrored(inner[0], inner[1]), ...inner, mirrored(inner.at(-1), inner.at(-2))];
  const segments = inner.slice(1).map((end, index) => {
    const start = inner[index];
    const [x, y] = centripetalTangents(all.slice(index, index + 4), tension);
    return [start[0] + x[0] * THIRD, start[1] + y[0] * THIRD, end[0] - x[1] * THIRD, end[1] - y[1] * THIRD, ...end];
  });
  const ascending = segments.every(([x1, , x2, , x], index) => [x1, x2].every((at) => at >= inner[index][0] && at <= x));
  return ascending ? { kind: "bezierPath", segments } : gap("The curve through the points goes back in time");
}

/** The slope at each point of a curve that never leaves the values around it: the mean of the
 * slopes on both sides, level where a side is level, and shortened where it would overshoot. */
function monotoneSlopes(frames) {
  const rises = frames.slice(1).map(({ offset, value }, index) => (value - frames[index].value) / (offset - frames[index].offset));
  const slopes = frames.map((_, index) => {
    const [before = rises[index], after = before] = [rises[index - 1], rises[index]];
    return (before + after) / 2;
  });
  rises.forEach((rise, index) => {
    const pair = [slopes[index], slopes[index + 1]];
    const length = rise === 0 ? 0 : Math.hypot(...pair) / Math.abs(rise);
    if (rise !== 0 && length <= LONGEST) return;
    const share = rise === 0 ? 0 : SHORTENED / length;
    slopes[index] = pair[0] * share;
    slopes[index + 1] = pair[1] * share;
  });
  return slopes;
}
// Compose shortens a pair of slopes to 3 times the rise only from 9 times on.
const LONGEST = 9;
const SHORTENED = 3;

/** Keyframes joined by one smooth curve: each segment gets the easing that has its slopes. */
export function smoothFrames(frames) {
  if (!frames.every(({ value }) => Number.isFinite(value))) gap("A smooth curve through keyframes needs numbers at all of them");
  if (frames.some(({ easing }) => easing)) gap("A curve of its own inside a smooth curve through keyframes has no form in the model");
  const slopes = monotoneSlopes(frames);
  return frames.map((frame, index) => {
    const next = frames[index + 1];
    const rise = next && next.value - frame.value;
    if (!rise) return frame;
    const share = (slope) => (slope * (next.offset - frame.offset) * THIRD) / rise;
    return { ...frame, easing: { kind: "cubicBezier", points: [THIRD, share(slopes[index]), 2 * THIRD, 1 - share(slopes[index + 1])] } };
  });
}
