// Two properties that follow the two coordinates of a path at a constant speed. The path
// becomes straight pieces, as in Android itself, which allows half a pixel between a piece
// and the curve.
import { cubicOf } from "./motion-path.mjs";
import { gap } from "./motion-table.mjs";

const TOLERANCE = 0.5;
const middle = ([x1, y1], [x2, y2]) => [(x1 + x2) / 2, (y1 + y2) / 2];

/** How far a cubic can be from the straight line between its ends: three quarters of how far
 * its control points are from the points at a third and two thirds of that line. */
function bend([start, one, two, end]) {
  const off = (point, share) => Math.hypot(...point.map((value, axis) => value - start[axis] - (end[axis] - start[axis]) * share));
  return 0.75 * Math.max(off(one, 1 / 3), off(two, 2 / 3));
}

/** The ends of the pieces of a cubic, after its start. */
function pieces(cubic) {
  if (bend(cubic) <= TOLERANCE) return [cubic[3]];
  const [start, one, two, end] = cubic;
  const [first, inner, last] = [middle(start, one), middle(one, two), middle(two, end)];
  const [before, after] = [middle(first, inner), middle(inner, last)];
  const half = middle(before, after);
  return [...pieces([start, first, before, half]), ...pieces([half, after, last, end])];
}

/** The keyframes `{ offset, value: [x, y] }` of a point that follows the path. */
export function framesAlong(segments) {
  if (typeof segments === "string") gap(segments);
  const [first, ...rest] = segments;
  if (first?.kind !== "move" || !rest.length) gap("A path of values needs path data that starts at a point");
  const points = [[first.x, first.y]];
  let from = first;
  for (const segment of rest) {
    const [x1, y1, x2, y2, x, y] = cubicOf(segment, from);
    points.push(...pieces([[from.x, from.y], [x1, y1], [x2, y2], [x, y]]));
    from = segment;
  }
  let length = 0;
  const lengths = points.map((point, index) => (length += index ? Math.hypot(point[0] - points[index - 1][0], point[1] - points[index - 1][1]) : 0));
  if (!length) gap("A path of values must have a length");
  return points.map((value, index) => ({ offset: lengths[index] / length, value })).filter(({ offset }, index, all) => !index || offset > all[index - 1].offset);
}
