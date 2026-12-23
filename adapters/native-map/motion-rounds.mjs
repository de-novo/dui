// A screen that is cut by round corners while another one lies over it, such as the page below a
// sheet of iOS. The corners start at those of the device and end at those of the transition.
import { superellipseSegments } from "./rounded-superellipse.mjs";
import { gap, numberOf } from "./motion-table.mjs";
import { thinned } from "./motion-thin.mjs";

/** Straight lines between the keyframes miss no point of the outline by more than this. */
const SEEN = 0.1;
const LOOKS = 32;
/** A corner of this radius cuts nothing that shows. It keeps the outline's segments the same
 * from a square corner to a round one, so that they blend. */
const LEAST = 0.1;

/** The corners of a screen without a sheet: the platform reads the radius of the device from the
 * room it leaves at the top, and takes a small one for none. The lower corners stay square. */
function deviceCorners({ room, share, over }, values, platform) {
  const radius = numberOf(platform, values[room], room) * share;
  const top = radius > over ? radius : 0;
  return [top, top, 0, 0];
}

/** How far a blend of two outlines lies from the true one, across its curves: a point that slides
 * along the outline changes nothing. */
function misses([, outline], [, start], [, end], share) {
  const away = ({ kind, x, y, x2, y2 }, index) => {
    if (kind !== "cubic") return 0;
    const [dx, dy] = ["x", "y"].map((axis) => start[index][axis] + (end[index][axis] - start[index][axis]) * share).map((place, axis) => place - [x, y][axis]);
    const [along, up] = [x - x2, y - y2];
    return Math.abs(dx * up - dy * along) / Math.hypot(along, up);
  };
  return Math.max(...outline.map(away));
}

function outline(radii, { width, height }) {
  const corners = radii.map((radius) => Math.max(radius, LEAST)).map((radius) => ({ x: radius, y: radius }));
  return superellipseSegments({ left: 0, top: 0, right: width, bottom: height }, corners);
}

/** The cut of one phase, as keyframes of `clipShape`. It is there only while something lies over
 * the screen, so it ends with the way back. */
export function roundsEffect({ rounds }, values, phase, { platform, size }) {
  if (![size?.width, size?.height].every(Number.isFinite)) gap("The size of the element is not known");
  const alone = deviceCorners(rounds.device, values, platform);
  const looks = Array.from({ length: LOOKS + 1 }, (_, index) => index / LOOKS).map((offset) => {
    const covered = phase === "exit" ? offset : 1 - offset;
    return [offset, outline(alone.map((radius) => radius + (rounds.to - radius) * covered), size)];
  });
  const keyframes = thinned(looks, SEEN, misses).map(([offset, segments]) => ({ offset, value: { kind: "clipShape", clips: [{ shape: { path: { segments } } }] } }));
  if (phase === "enter") keyframes.push({ offset: 1, value: { kind: "keyword", value: "none" } });
  return { tracks: [{ property: "clipShape", keyframes }] };
}
