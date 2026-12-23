// Circles that UIKit's physics let touch a boundary, a box or each other. A circle touches at one
// point on the way to its middle, so that it may touch anywhere and may turn while it does.
import { contactOf, SKIN } from "./body-impact.mjs";

const nearestOn = ([x, y], [a, b], [c, d]) => {
  const [u, v] = [c - a, d - b];
  const share = Math.min(1, Math.max(0, ((x - a) * u + (y - b) * v) / (u ** 2 + v ** 2 || 1)));
  return [a + share * u, b + share * v];
};

/** The corners of an item where they are now. */
const cornersOf = ({ x, y, angle, shape }) => shape.corners.map(([u, v]) => [x + u * Math.cos(angle) - v * Math.sin(angle), y + u * Math.sin(angle) + v * Math.cos(angle)]);

const endsOf = ({ axis, at, low, high }) => [low, high].map((end) => (axis === "x" ? [at, end] : [end, at]));

/** Where a circle and what it meets are nearest: the way between them, the room that is left and
 * the point. */
function nearest({ ball, other, line }) {
  const middle = [ball.x, ball.y];
  const beside = other?.shape.radius ?? 0;
  const point = other ? (beside ? [other.x, other.y] : sidesOf(cornersOf(other), middle)) : nearestOn(middle, ...endsOf(line));
  const way = point.map((part, axis) => part - middle[axis]);
  const length = Math.hypot(...way);
  const normal = way.map((part) => part / (length || 1));
  const room = length - ball.shape.radius - beside;
  // They press on each other in the middle between their skins.
  const away = ball.shape.radius + (room + ball.shape.skin - (other?.shape.skin ?? SKIN)) / 2;
  const at = normal.map((part, axis) => middle[axis] + part * away);
  return { normal, room, at, points: [{ room, at }] };
}

function sidesOf(corners, middle) {
  const points = corners.map((from, index) => nearestOn(middle, from, corners[(index + 1) % corners.length]));
  const far = ([x, y]) => Math.hypot(x - middle[0], y - middle[1]);
  return points.reduce((best, point) => (far(point) < far(best) ? point : best));
}

/** The contact of a circle with a boundary, or with another item. */
export const roundContact = ({ ball, other, line, matter }) => contactOf({ item: ball, other, matter, nearest: () => nearest({ ball, other, line }) });
