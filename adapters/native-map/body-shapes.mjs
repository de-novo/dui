// The shape that an item of UIKit's physics has for its weight and its contacts
// (`collisionBoundsType`, `collisionBoundingPath`, `UIDynamicItemGroup`): the `area`, the way
// `middle` from its centre of mass to the middle of the item, `spread`, the turning mass for a
// mass of 1, and its `corners` around the centre of mass or, for a circle, the `radius`.
import { SKIN } from "./body-impact.mjs";
import { gap } from "./motion-table.mjs";
import { pointAt, subpaths } from "./path-geometry.mjs";

/** How far the handles of the four curves of an oval reach. */
const ROUND = 0.5522847498;
/** Two places closer than this are the same. */
export const SAME = 1e-6;
/** The length of the lines that it makes of a curve, and how much the middle of the curve counts
 * for that against its ends. All 26 measured outlines have the number of lines this gives. */
const LINE = 10;
const MIDDLE = 0.35;

const crossOf = ([x, y], [u, v]) => x * v - u * y;

/** The shape between points in the space of the item, whose middle is 0, 0. */
function outlined(points) {
  const sides = points.map((from, index) => ({ from, to: points[(index + 1) % points.length], cross: crossOf(from, points[(index + 1) % points.length]) }));
  const sum = (of) => sides.reduce((total, side) => total + of(side), 0);
  const area = sum(({ cross }) => cross) / 2;
  const [x, y] = [0, 1].map((axis) => sum(({ from, to, cross }) => (from[axis] + to[axis]) * cross) / (6 * area));
  const turning = sum(({ from, to, cross }) => cross * [0, 1].reduce((total, axis) => total + from[axis] ** 2 + from[axis] * to[axis] + to[axis] ** 2, 0)) / 12;
  return { area: Math.abs(area), middle: [0 - x, 0 - y], spread: turning / area - x ** 2 - y ** 2, corners: points.map(([u, v]) => [u - x, v - y]), skin: SKIN };
}

/** How many lines UIKit makes of a part of a path, from how fast its curve goes at the ends and
 * in the middle. */
function linesOf({ x, y }, part) {
  if (part.kind === "line") return 1;
  const points = [[x, y], [part.x1, part.y1], ...(part.kind === "cubic" ? [[part.x2, part.y2]] : []), [part.x, part.y]];
  const degree = points.length - 1;
  const speed = (weights) => degree * Math.hypot(...[0, 1].map((axis) => weights.reduce((sum, weight, index) => sum + weight * (points[index + 1][axis] - points[index][axis]), 0)));
  const [first, last] = [0, degree - 1].map((end) => speed(points.slice(1).map((_, index) => Number(index === end))));
  const middle = speed(degree === 3 ? [0.25, 0.5, 0.25] : [0.5, 0.5]);
  const length = MIDDLE * middle + ((1 - MIDDLE) * (first + last)) / 2;
  return Math.max(1, Math.floor(length / LINE + SAME));
}

function pathPoints(segments) {
  const paths = subpaths(segments);
  if (paths.length !== 1) gap("The outline of the item is not one closed path");
  let from = paths[0].start;
  const points = paths[0].parts.flatMap((part) => {
    const steps = linesOf(from, part);
    const made = Array.from({ length: steps }, (_, index) => pointAt(from, part, (index + 1) / steps));
    from = made.at(-1);
    return made;
  });
  return [paths[0].start, ...points].map(({ x, y }) => [x, y]).filter(([x, y], index, all) => index === 0 || Math.hypot(x - all[0][0], y - all[0][1]) > SAME);
}

/** The shape of an item with a `size` and maybe a `shape` or a `path`. */
export function shapeOf({ size: { width, height }, shape = "rectangle", path }) {
  if (path) return outlined(pathPoints(path));
  if (shape === "rectangle") {
    const [x, y] = [width / 2, height / 2];
    return { ...outlined([[-x, -y], [x, -y], [x, y], [-x, y]]), box: true, skin: 0 };
  }
  if (shape !== "ellipse") gap("The shape of the item is not known", shape);
  if (width === height) return { area: (Math.PI * width ** 2) / 4, middle: [0, 0], spread: width ** 2 / 8, radius: width / 2, skin: 0 };
  const [x, y, u, v] = [width / 2, height / 2, (ROUND * width) / 2, (ROUND * height) / 2];
  const curve = (x1, y1, x2, y2, end, down) => ({ kind: "cubic", x1, y1, x2, y2, x: end, y: down });
  return outlined(pathPoints([{ kind: "move", x, y: 0 }, curve(x, v, u, y, 0, y), curve(-u, y, -x, v, -x, 0), curve(-x, -v, -u, -y, 0, -y), curve(u, -y, x, -v, x, 0), { kind: "close" }]));
}

/** The shape of items that move together, given as `{ x, y, size, shape }`, and its middle: that
 * of the box around them. UIKit counts the weight of a box where the box is, and that of any other
 * shape in the middle of the group. */
export function groupShape(members) {
  const [x, y] = [["x", "width"], ["y", "height"]].map(([place, size]) => {
    const edge = (sign) => Math.max(...members.map((member) => member[place] * sign + member.size[size] / 2));
    return (edge(1) - edge(-1)) / 2;
  });
  const area = members.reduce((sum, { shape }) => sum + shape.area, 0);
  const placed = members.map((member) => ({ shape: member.shape, at: (member.shape.box ? [member.x - x, member.y - y] : [0, 0]).map((part, axis) => part - member.shape.middle[axis]) }));
  const mean = [0, 1].map((axis) => placed.reduce((sum, { shape, at }) => sum + shape.area * at[axis], 0) / area);
  const spread = placed.reduce((sum, { shape, at }) => sum + shape.area * (shape.spread + (at[0] - mean[0]) ** 2 + (at[1] - mean[1]) ** 2), 0) / area;
  const corners = placed.every(({ shape }) => shape.box) ? placed.flatMap(({ shape, at }) => shape.corners.map((corner) => corner.map((part, axis) => part + at[axis] - mean[axis]))) : undefined;
  return { x, y, shape: { area, middle: [0 - mean[0], 0 - mean[1]], spread, corners, skin: 0 } };
}

/** How far an item reaches along an axis (0 or 1) on one side of its centre of mass, and from
 * where to where it is that wide. */
export function sideOf({ shape: { corners } }, axis, sign) {
  if (!corners) return gap("dynamicShape");
  const reach = Math.max(...corners.map((corner) => corner[axis] * sign));
  const across = corners.filter((corner) => reach - corner[axis] * sign < SAME).map((corner) => corner[1 - axis]);
  return { reach, low: Math.min(...across), high: Math.max(...across) };
}
