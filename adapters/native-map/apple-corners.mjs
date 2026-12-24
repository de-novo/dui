// A rectangle with the corners of Apple's platforms, as the path segments SwiftUI's `Path` gives
// (fixtures/native-corners). It starts in the middle of the straight part of its right side and
// goes on clockwise, which decides what a trimmed outline shows.
//
// A circular corner is one cubic. A continuous corner is three, whose middle one never changes,
// while the outer two get shorter where a side has no room for them.
// `adapters/render-gpui/src/shared/continuous_corner.rs` paints the same corner.

/** How far a corner with enough room reaches, in radii. */
const FULL = 1.528665;
/** The points in the middle, in radii from the corner of the box, up to the diagonal. */
const JOINT = [0.074911, 0.631494];
const HANDLE = [0.16906, 0.372824];

/** The handles of the cubic that stands for a quarter of a circle, in radii from its corner. */
const QUARTER = 1 - (4 / 3) * Math.tan(Math.PI / 8);
const CIRCULAR = [[0, 1], [0, QUARTER], [QUARTER, 0], [1, 0]];

const swap = ([x, y]) => [y, x];

/** The ten points of a continuous corner, from the vertical side on, in radii. */
function continuousCorner(across, down) {
  const ends = (reach) => {
    const room = (reach - 1) / (FULL - 1);
    return [reach, 0.96 + 0.12849 * room, 0.82 + 0.048407 * room];
  };
  const [rise, rise1, rise2] = ends(down);
  const [run, run1, run2] = ends(across);
  return [[0, rise], [0, rise1], [0, rise2], JOINT, HANDLE, swap(HANDLE), swap(JOINT), [run2, 0], [run1, 0], [run, 0]];
}

const reachOf = (side, own, beside) => Math.min(FULL, Math.max(1, side / (own + beside)));

/** `radii` ({x, y}) from the top left corner on, clockwise, already fitted to the sides. */
export function cornerSegments({ left, top, right, bottom }, radii, isContinuous) {
  const [width, height] = [right - left, bottom - top];
  // The corners in the order of the path, each with the one it shares its horizontal side with
  // and the one it shares its vertical side with.
  const corners = [
    { own: 2, beside: 3, below: 1, from: [right, bottom], into: [-1, -1] },
    { own: 3, beside: 2, below: 0, from: [left, bottom], into: [1, -1] },
    { own: 0, beside: 1, below: 3, from: [left, top], into: [1, 1] },
    { own: 1, beside: 0, below: 2, from: [right, top], into: [-1, 1] },
  ];
  const drawn = corners.map(({ own, beside, below, from, into }) => {
    const { x: rx, y: ry } = radii[own];
    if (rx <= 0 || ry <= 0) return [from];
    const corner = isContinuous ? continuousCorner(reachOf(width, rx, radii[beside].x), reachOf(height, ry, radii[below].y)) : CIRCULAR;
    const points = corner.map(([x, y]) => [from[0] + into[0] * rx * x, from[1] + into[1] * ry * y]);
    // Clockwise, the top right and the bottom left corner start on their horizontal side.
    return into[0] === into[1] ? points : points.reverse();
  });
  const start = { x: right, y: (drawn[3].at(-1)[1] + drawn[0][0][1]) / 2 };
  return [{ kind: "move", ...start }, ...drawn.flatMap(curvesOf), { kind: "close" }];
}

/** The line to a corner and its curves. */
function curvesOf([[x, y], ...points]) {
  const curves = [];
  for (let at = 0; at < points.length; at += 3) {
    const [[x1, y1], [x2, y2], [endX, endY]] = points.slice(at, at + 3);
    curves.push({ kind: "cubic", x1, y1, x2, y2, x: endX, y: endY });
  }
  return [{ kind: "line", x, y }, ...curves];
}
