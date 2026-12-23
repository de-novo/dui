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

/** The tangents of a Kochanek-Bartels spline over each segment, as Core Animation has them
 * (D. Kochanek and R. Bartels, "Interpolating Splines with Local Tension, Continuity, and Bias
 * Control", SIGGRAPH 1984). At an end the way beyond it counts as going on alike. */
function weightedTangents(frames, { tension = [], continuity = [], bias = [] }) {
  const ways = frames.slice(1).map(({ offset, value }, index) => ({ rise: value - frames[index].value, time: offset - frames[index].offset }));
  const tangent = (index, side) => {
    const here = ways[index + (side > 0 ? 0 : -1)];
    const [before, after] = [ways[index - 1] ?? here, ways[index] ?? here];
    const [t, c, b] = [tension, continuity, bias].map((list) => list[index] ?? 0);
    const mixed = ((1 + side * c) * (1 + b) * before.rise + (1 - side * c) * (1 - b) * after.rise) / 2;
    return ((1 - t) * mixed * 2 * here.time) / (before.time + after.time);
  };
  return ways.map((_, index) => [tangent(index, 1), tangent(index + 1, -1)]);
}

/** One segment of a cubic with its tangents. A segment that ends where it began has no share of
 * the way, so it becomes two. */
export function cubicSegment(from, to, [start, end]) {
  const [rise, time] = [to.value - from.value, to.offset - from.offset];
  if (rise) return [{ ...from, easing: { kind: "cubicBezier", points: [THIRD, (start * THIRD) / rise, 2 * THIRD, 1 - (end * THIRD) / rise] } }];
  if (!start && !end) return [from];
  const middle = { offset: from.offset + time / 2, value: from.value + (start - end) / 8 };
  if (middle.value === from.value) gap("A curve that swings evenly around the value it starts from has no form in the model");
  const slope = -(start + end) / 8;
  return [...cubicSegment(from, middle, [start / 2, slope]), ...cubicSegment(middle, to, [slope, end / 2])];
}

/** Keyframes joined by one smooth curve: each segment gets the easing that has its slopes.
 * `weights` are those of a Kochanek-Bartels spline; without them the curve never overshoots. */
export function smoothFrames(all, weights) {
  const frames = all.filter(({ offset, value }, index) => index === 0 || offset !== all[index - 1].offset || value !== all[index - 1].value);
  if (!frames.every(({ value }) => Number.isFinite(value))) gap("A smooth curve through keyframes needs numbers at all of them");
  if (frames.some(({ easing }) => easing)) gap("A curve of its own inside a smooth curve through keyframes has no form in the model");
  const slopes = weights ? undefined : monotoneSlopes(frames);
  const tangents = weights ? weightedTangents(frames, weights) : frames.slice(1).map(({ offset }, index) => [slopes[index], slopes[index + 1]].map((slope) => slope * (offset - frames[index].offset)));
  return [...tangents.flatMap((pair, index) => cubicSegment(frames[index], frames[index + 1], pair)), frames.at(-1)];
}

/** Keyframes at offsets that keep the speed the same, as far as numbers or points are apart. */
export function pacedFrames(frames) {
  const coordinates = ({ value }) => (typeof value === "number" ? [value] : Array.isArray(value) ? value : Object.values(value ?? {}));
  const all = frames.map(coordinates);
  if (!all.every((point) => point.length === all[0].length && point.length > 0 && point.every(Number.isFinite))) gap("The distance between keyframes is known for numbers and points only");
  let way = 0;
  const ways = all.map((point, index) => (way += index ? Math.hypot(...point.map((value, axis) => value - all[index - 1][axis])) : 0));
  return way ? frames.map((frame, index) => ({ ...frame, offset: ways[index] / way })) : frames;
}
