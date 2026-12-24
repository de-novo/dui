// Two outlines put together as one path, without computing where they cross: side by side in one
// path, both the same way round, they fill what either covers, and by the even-odd rule what only
// one of them covers. That holds for outlines that each go around one area once.
import { rectSegments } from "./drawn-shapes.mjs";
import { flattenSegments, reverseSegments, subpaths } from "./path-geometry.mjs";
import { pathShapeSegments } from "./vector-outline.mjs";

/** The most lines a curved outline is compared in with itself. */
const MOST_LINES = 1000;

const cross = (from, to, other) => (to.x - from.x) * (other.y - from.y) - (to.y - from.y) * (other.x - from.x);

/** The corners of an outline of one closed subpath, its curves as short lines, or undefined. */
function cornersOf(segments) {
  const [path, ...more] = subpaths(flattenSegments(segments, 0.05));
  if (!path || more.length > 0) return;
  const points = [path.start, ...path.parts].map(({ x, y }) => ({ x, y }));
  return points.filter(({ x, y }, at) => {
    const next = points[(at + 1) % points.length];
    return Math.hypot(next.x - x, next.y - y) > 1e-6;
  });
}

/** Whether an outline goes around one area once: no two of its lines cross. */
function goesRoundOnce(points) {
  if (!points || points.length < 3 || points.length > MOST_LINES) return false;
  const line = (at) => [points[at], points[(at + 1) % points.length]];
  const apart = (one, two) => {
    const [[a, b], [c, d]] = [line(one), line(two)];
    return cross(a, b, c) * cross(a, b, d) > 0 || cross(c, d, a) * cross(c, d, b) > 0;
  };
  for (let one = 0; one < points.length; one += 1)
    for (let two = one + 2; two < points.length; two += 1) {
      const isNext = one === 0 && two === points.length - 1;
      if (!isNext && !apart(one, two)) return false;
    }
  return true;
}

const areaOf = (points) =>
  points.reduce((sum, { x, y }, at) => {
    const next = points[(at + 1) % points.length];
    return sum + x * next.y - next.x * y;
  }, 0);

/** Both outlines in one path the same way round, or undefined where that says something else. */
export function sideBySide(first, second) {
  const [one, two] = [first, second].map(cornersOf);
  if (!goesRoundOnce(one) || !goesRoundOnce(two)) return;
  const isSameWay = areaOf(one) * areaOf(two) > 0;
  return [...first, ...(isSameWay ? second : pathShapeSegments(reverseSegments(second)))];
}

/** Everything but what an outline covers, as one path by the even-odd rule: a rectangle around it
 * and the `others` it is taken from, with the outline inside. */
export function allBut(segments, others) {
  if (!goesRoundOnce(cornersOf(segments))) return;
  const points = [segments, ...others].flatMap((one) => flattenSegments(one)).filter(({ kind }) => kind !== "close");
  const [across, down] = [points.map(({ x }) => x), points.map(({ y }) => y)];
  const around = { left: Math.min(...across) - 1, top: Math.min(...down) - 1, right: Math.max(...across) + 1, bottom: Math.max(...down) + 1 };
  return [...rectSegments(around), ...segments];
}
