type Data = Record<string, any>;
import { physics } from "./rust.mts";
// Circles that UIKit's physics let touch a boundary, a box or each other. A circle touches at one
// point on the way to its middle, so that it may touch anywhere and may turn while it does.
import { contactOf, SKIN } from "./body-impact.mts";

const nearestOn = ([x, y]: any, [a, b]: any, [c, d]: any) => {
  const [u, v] = physics.body_line(x, y, a, b, c, d);
  return [u, v];
};

/** The corners of an item where they are now. */
const cornersOf = ({ x, y, angle, shape }: Data) =>
  shape.corners.map(([u, v]: any) => [
    x + u * Math.cos(angle) - v * Math.sin(angle),
    y + u * Math.sin(angle) + v * Math.cos(angle),
  ]);

const endsOf = ({ axis, at, low, high }: Data) =>
  [low, high].map((end: any) => (axis === "x" ? [at, end] : [end, at]));

/** Where a circle and what it meets are nearest: the way between them, the room that is left and
 * the point. */
function nearest({ ball, other, line }: Data) {
  const middle = [ball.x, ball.y];
  const beside = other?.shape.radius ?? 0;
  const point = other
    ? beside
      ? [other.x, other.y]
      : sidesOf(cornersOf(other), middle)
    : nearestOn(middle, ...(endsOf(line) as [number[], number[]]));
  const way = point.map((part: any, axis: any) => part - middle[axis]);
  const length = Math.hypot(...way);
  const normal = way.map((part: any) => part / (length || 1));
  const room = length - ball.shape.radius - beside;
  // They press on each other in the middle between their skins.
  const away = ball.shape.radius + (room + ball.shape.skin - (other?.shape.skin ?? SKIN)) / 2;
  const at = normal.map((part: any, axis: any) => middle[axis] + part * away);
  return { normal, room, at, points: [{ room, at }] };
}

function sidesOf(corners: any, middle: any) {
  const points = corners.map((from: any, index: number) =>
    nearestOn(middle, from, corners[(index + 1) % corners.length]),
  );
  const far = ([x, y]: any) => Math.hypot(x - middle[0], y - middle[1]);
  return points.reduce((best: any, point: any) => (far(point) < far(best) ? point : best));
}

/** The contact of a circle with a boundary, or with another item. */
export const roundContact = ({ ball, other, line, matter }: Data) =>
  contactOf({ item: ball, other, matter, nearest: () => nearest({ ball, other, line }) });
