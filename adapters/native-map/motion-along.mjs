// A layer that follows a path of points in its parent (`CAKeyframeAnimation.path`), and turns with
// it where it says so.
import { cubicSegment } from "./motion-splines.mjs";
import { gap } from "./motion-table.mjs";
import { thinned } from "./motion-thin.mjs";

/** One segment of a path as the four points of a cubic. */
const CUBICS = {
  line: ({ x, y }, from) => [from, mixed(from, { x, y }, 1 / 3), mixed(from, { x, y }, 2 / 3), { x, y }],
  quad: ({ x1, y1, x, y }, from) => [from, mixed(from, { x: x1, y: y1 }, 2 / 3), mixed({ x, y }, { x: x1, y: y1 }, 2 / 3), { x, y }],
  cubic: ({ x1, y1, x2, y2, x, y }, from) => [from, { x: x1, y: y1 }, { x: x2, y: y2 }, { x, y }],
};
const mixed = (from, to, share) => ({ x: from.x + (to.x - from.x) * share, y: from.y + (to.y - from.y) * share });

/** The pieces of a path that each take one step between two keyframes. */
function piecesOf(segments) {
  if (typeof segments === "string") gap(segments);
  const [first, ...rest] = segments;
  if (first?.kind !== "move" || !rest.length) gap("The path does not start at a point");
  let from = { x: first.x, y: first.y };
  return rest.map((segment) => {
    const written = segment.kind === "close" ? { kind: "line", x: first.x, y: first.y } : segment;
    const piece = (CUBICS[written.kind] ?? gap("A path with this segment is not followed", segment.kind))(written, from);
    from = piece[3];
    return piece;
  });
}

const cubicAt = (points, t) => [0, 1, 2].reduce((all) => all.slice(1).map((point, index) => mixed(all[index], point, t)), points)[0];

/** The direction of the path at a point, in degrees that go on without a jump. */
function directionAt(piece, t, before) {
  const [from, to] = [cubicAt(piece, Math.max(0, t - TANGENT)), cubicAt(piece, Math.min(1, t + TANGENT))];
  const degrees = (Math.atan2(to.y - from.y, to.x - from.x) * 180) / Math.PI;
  return before === undefined ? degrees : degrees + 360 * Math.round((before - degrees) / 360);
}
const TANGENT = 1e-4;
const FINE = 200;
/** Points and degrees that no one sees. */
const SEEN = 0.05;

/** Close points of the path: `[offset, x, y, degrees]`. */
function pointsOf(pieces, times) {
  let degrees;
  return pieces.flatMap((piece, index) =>
    Array.from({ length: FINE + 1 }, (_, step) => {
      const { x, y } = cubicAt(piece, step / FINE);
      degrees = directionAt(piece, step / FINE, degrees);
      return [times[index] + ((times[index + 1] - times[index]) * step) / FINE, x, y, degrees];
    }),
  );
}

/** The same points at an even speed. Core Animation adds up the length from straight pieces, so it
 * is up to 0.3 points elsewhere on its way. */
function evenly(rows) {
  let way = 0;
  const ways = rows.map(([, x, y], index) => (way += index ? Math.hypot(x - rows[index - 1][1], y - rows[index - 1][2]) : 0));
  return rows.map((row, index) => [ways[index] / way, ...row.slice(1)]);
}

/** One coordinate along the pieces: exact, as each coordinate of a cubic is a cubic too. */
function coordinate(pieces, times, axis) {
  const frames = pieces.flatMap((piece, index) => {
    const [a, b, c, d] = piece.map((point) => point[axis]);
    return cubicSegment({ offset: times[index], value: a }, { offset: times[index + 1], value: d }, [3 * (b - a), 3 * (d - c)]);
  });
  return [...frames, { offset: 1, value: pieces.at(-1)[3][axis] }];
}

const TURNS = { rotateAuto: 0, auto: 0, rotateAutoReverse: 180, autoReverse: 180 };

/** The ways along a path: `x`, `y` and, where the layer turns with it, `degrees`. */
export function alongPath({ segments, times: given, paced, rotationMode }) {
  const pieces = piecesOf(segments);
  const offsets = given ?? Array.from({ length: pieces.length + 1 }, (_, index) => index / pieces.length);
  if (offsets.length !== pieces.length + 1) gap("The path has another number of steps than the keyframes");
  const even = paced && !given;
  const rows = pointsOf(pieces, offsets);
  const spread = even ? evenly(rows) : rows;
  const frames = (columns) => thinned(spread.map((row) => [row[0], ...columns.map((column) => row[column])]), SEEN).map(([offset, value]) => ({ offset, value }));
  const ways = even ? { x: frames([1]), y: frames([2]) } : { x: coordinate(pieces, offsets, "x"), y: coordinate(pieces, offsets, "y") };
  if (rotationMode === undefined || rotationMode === null) return ways;
  const extra = TURNS[String(rotationMode).replace(/^.*\./, "")] ?? gap("The way the layer turns is not known", rotationMode);
  return { ...ways, degrees: frames([3]).map((frame) => ({ ...frame, value: frame.value + extra })) };
}
