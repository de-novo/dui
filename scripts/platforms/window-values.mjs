// What a window shows at a time while the animations of a navigation run on it, as Android
// measures a Transformation: the scale and the place of its corner in dp, its alpha, and how far
// its edges are drawn out. Used by android-windows.test.mjs.
import { between, shownAt } from "./play-motion.mjs";

/** The time of an animation from its start, held at its ends. */
const localTime = ({ timing }, time) => Math.min(Math.max(time - (timing.delayMs ?? 0), 0), timing.durationMs);

/** The affine map that one transform animation gives the box: `[a, b, c, d, e, f]` of its corner. */
function mapOf(animation, time, box) {
  const { corners } = shownAt([{ ...animation, target: "card", timing: { ...animation.timing, delayMs: 0 } }], localTime(animation, time), box);
  const [[x0, y0], [x1, y1], , [x3, y3]] = corners;
  const [a, b, c, d] = [(x1 - x0) / box.width, (y1 - y0) / box.width, (x3 - x0) / box.height, (y3 - y0) / box.height];
  // The corner moves from (-w/2, -h/2) around the middle; the map is of the corner at the origin.
  return [a, b, c, d, x0 + box.width / 2, y0 + box.height / 2];
}

/** `outer` after `inner`. */
const then = ([a, b, c, d, e, f], [p, q, r, s, t, u]) => [a * p + c * q, b * p + d * q, a * r + c * s, b * r + d * s, a * t + c * u + e, b * t + d * u + f];

/** The edges that `edgeExtend` draws out at a time. */
function extensionOf(animation, time) {
  const track = animation.tracks.find(({ property }) => property === "filter");
  const [from, to, share] = between(track, { ...animation.timing, delayMs: 0 }, localTime(animation, time));
  const side = (name) => {
    const [one, other] = [from, to].map(({ value }) => value.operations.find(({ kind }) => kind === "edgeExtend")[name].value);
    return one + (other - one) * share;
  };
  return ["left", "top", "right", "bottom"].map(side);
}

/** `{ scaleX, scaleY, x, y, alpha, extension }` of the window; the transforms apply in the order
 * of the animations, as the children of an Android set do. */
export function windowAt(animations, time, box) {
  let map = [1, 0, 0, 1, 0, 0];
  let alpha = 1;
  let extension = [0, 0, 0, 0];
  for (const animation of animations) {
    const properties = animation.tracks.map(({ property }) => property);
    if (properties.includes("transform")) map = then(mapOf(animation, time, box), map);
    if (properties.includes("opacity")) alpha *= shownAt([{ ...animation, target: "card", timing: { ...animation.timing, delayMs: 0 } }], localTime(animation, time), box).opacity;
    if (properties.includes("filter")) extension = extensionOf(animation, time);
  }
  return { scaleX: map[0], scaleY: map[3], x: map[4], y: map[5], alpha, extension };
}
