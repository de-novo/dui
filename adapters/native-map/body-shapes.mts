type Data = Record<string, any>;
import { physics } from "./rust.mts";
// The shape that an item of UIKit's physics has for its weight and its contacts
// (`collisionBoundsType`, `collisionBoundingPath`, `UIDynamicItemGroup`): the `area`, the way
// `middle` from its centre of mass to the middle of the item, `spread`, the turning mass for a
// mass of 1, and its `corners` around the centre of mass or, for a circle, the `radius`.
import { SKIN } from "./body-impact.mts";
import { gap } from "./motion-table.mts";
import { pointAt, subpaths } from "./drawing.mts";

/** How far the handles of the four curves of an oval reach. */
const ROUND = 0.5522847498;
/** Two places closer than this are the same. */
export const SAME = 1e-6;
/** The length of the lines that it makes of a curve, and how much the middle of the curve counts
 * for that against its ends. All 26 measured outlines have the number of lines this gives. */
const LINE = 10;
const MIDDLE = 0.35;

function outlined(points: any) {
  const [area, x, y, spread] = physics.outline(points);
  return {
    area,
    middle: [0 - x, 0 - y],
    spread,
    corners: points.map(([u, v]: any) => [u - x, v - y]),
    skin: SKIN,
  };
}

/** How many lines UIKit makes of a part of a path, from how fast its curve goes at the ends and
 * in the middle. */
function linesOf({ x, y }: Data, part: any) {
  if (part.kind === "line") return 1;
  const points = [
    [x, y],
    [part.x1, part.y1],
    ...(part.kind === "cubic" ? [[part.x2, part.y2]] : []),
    [part.x, part.y],
  ];
  const degree = points.length - 1;
  const speed = (weights: any) =>
    degree *
    Math.hypot(
      ...[0, 1].map((axis: any) =>
        weights.reduce(
          (sum: any, weight: any, index: number) =>
            sum + weight * (points[index + 1][axis] - points[index][axis]),
          0,
        ),
      ),
    );
  const [first, last] = [0, degree - 1].map((end: any) =>
    speed(points.slice(1).map((_: any, index: number) => Number(index === end))),
  );
  const middle = speed(degree === 3 ? [0.25, 0.5, 0.25] : [0.5, 0.5]);
  const length = MIDDLE * middle + ((1 - MIDDLE) * (first + last)) / 2;
  return Math.max(1, Math.floor(length / LINE + SAME));
}

function pathPoints(segments: any) {
  const paths = subpaths(segments);
  if (paths.length !== 1) gap("The outline of the item is not one closed path");
  let from = paths[0].start;
  const points = paths[0].parts.flatMap((part: any) => {
    const steps = linesOf(from, part);
    const made = Array.from({ length: steps }, (_: any, index: number) =>
      pointAt(from, part, (index + 1) / steps),
    );
    from = made.at(-1);
    return made;
  });
  return [paths[0].start, ...points]
    .map(({ x, y }: Data) => [x, y])
    .filter(
      ([x, y]: any, index: number, all: any[]) =>
        index === 0 || Math.hypot(x - all[0][0], y - all[0][1]) > SAME,
    );
}

/** The shape of an item with a `size` and maybe a `shape` or a `path`. */
export function shapeOf({ size: { width, height }, shape = "rectangle", path }: Data) {
  if (path) return outlined(pathPoints(path));
  if (shape === "rectangle") {
    const [x, y] = [width / 2, height / 2];
    return {
      ...outlined([
        [-x, -y],
        [x, -y],
        [x, y],
        [-x, y],
      ]),
      box: true,
      skin: 0,
    };
  }
  if (shape !== "ellipse") gap("The shape of the item is not known", shape);
  if (width === height)
    return {
      area: (Math.PI * width ** 2) / 4,
      middle: [0, 0],
      spread: width ** 2 / 8,
      radius: width / 2,
      skin: 0,
    };
  const [x, y, u, v] = [width / 2, height / 2, (ROUND * width) / 2, (ROUND * height) / 2];
  const curve = (x1: any, y1: any, x2: any, y2: any, end: any, down: any) => ({
    kind: "cubic",
    x1,
    y1,
    x2,
    y2,
    x: end,
    y: down,
  });
  return outlined(
    pathPoints([
      { kind: "move", x, y: 0 },
      curve(x, v, u, y, 0, y),
      curve(-u, y, -x, v, -x, 0),
      curve(-x, -v, -u, -y, 0, -y),
      curve(u, -y, x, -v, x, 0),
      { kind: "close" },
    ]),
  );
}

/** The shape of items that move together, given as `{ x, y, size, shape }`, and its middle: that
 * of the box around them. UIKit counts the weight of a box where the box is, and that of any other
 * shape in the middle of the group. */
export function groupShape(members: any) {
  const [x, y] = [
    ["x", "width"],
    ["y", "height"],
  ].map(([place, size]: any) => {
    const edge = (sign: any) =>
      Math.max(...members.map((member: any) => member[place] * sign + member.size[size] / 2));
    return (edge(1) - edge(-1)) / 2;
  });
  const area = members.reduce((sum: any, { shape }: Data) => sum + shape.area, 0);
  const placed = members.map((member: any) => ({
    shape: member.shape,
    at: (member.shape.box ? [member.x - x, member.y - y] : [0, 0]).map(
      (part: any, axis: any) => part - member.shape.middle[axis],
    ),
  }));
  const mean = [0, 1].map(
    (axis: any) =>
      placed.reduce((sum: any, { shape, at }: Data) => sum + shape.area * at[axis], 0) / area,
  );
  const spread =
    placed.reduce(
      (sum: any, { shape, at }: Data) =>
        sum + shape.area * (shape.spread + (at[0] - mean[0]) ** 2 + (at[1] - mean[1]) ** 2),
      0,
    ) / area;
  const corners = placed.every(({ shape }: Data) => shape.box)
    ? placed.flatMap(({ shape, at }: Data) =>
        shape.corners.map((corner: any) =>
          corner.map((part: any, axis: any) => part + at[axis] - mean[axis]),
        ),
      )
    : undefined;
  return { x, y, shape: { area, middle: [0 - mean[0], 0 - mean[1]], spread, corners, skin: 0 } };
}

/** How far an item reaches along an axis (0 or 1) on one side of its centre of mass, and from
 * where to where it is that wide. */
export function sideOf({ shape: { corners } }: Data, axis: any, sign: any) {
  if (!corners) return gap("dynamicShape");
  const reach = Math.max(...corners.map((corner: any) => corner[axis] * sign));
  const across = corners
    .filter((corner: any) => reach - corner[axis] * sign < SAME)
    .map((corner: any) => corner[1 - axis]);
  return { reach, low: Math.min(...across), high: Math.max(...across) };
}
