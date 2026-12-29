// What a window shows at a time while the animations of a navigation run on it, as Android
// measures a Transformation: the scale and the place of its corner in dp, its alpha, and how far
// its edges are drawn out. Used by the Android proofs of dui-native-map.
import { between, shownAt } from "./play-motion.mts";

import { windowTime, windowMap, windowEdge } from "../../adapters/native-map/rust.mts";
type Data = Record<string, any>;
const localTime = ({ timing }: Data, time: number) =>
  windowTime(time, timing.delayMs ?? 0, timing.durationMs);
function sample(animation: Data, time: number, box: Data) {
  return shownAt(
    [{ ...animation, target: "card", timing: { ...animation.timing, delayMs: 0 } }],
    localTime(animation, time),
    box,
  );
}

/** The edges that `edgeExtend` draws out at a time. */
function extensionOf(animation: Data, time: number) {
  const track = animation.tracks.find(({ property }: Data) => property === "filter");
  const [from, to, share] = between(
    track,
    { ...animation.timing, delayMs: 0 },
    localTime(animation, time),
  );
  const side = (name: string) => {
    const [one, other] = [from, to].map(
      ({ value }) => value.operations.find(({ kind }: Data) => kind === "edgeExtend")[name].value,
    );
    return windowEdge(one, other, share);
  };
  return ["left", "top", "right", "bottom"].map(side);
}

/** `{ scaleX, scaleY, x, y, alpha, extension }` of the window; the transforms apply in the order
 * of the animations, as the children of an Android set do. */
export function windowAt(animations: Data[], time: number, box: Data) {
  const map = [1, 0, 0, 1, 0, 0];
  let alpha = 1;
  let extension = [0, 0, 0, 0];
  for (const animation of animations) {
    let transform = false,
      opacity = false,
      filter = false;
    for (const track of animation.tracks) {
      transform ||= track.property === "transform";
      opacity ||= track.property === "opacity";
      filter ||= track.property === "filter";
    }
    if (transform || opacity) {
      const frame = sample(animation, time, box);
      if (transform) windowMap(box.width, box.height, frame.corners, map);
      if (opacity) alpha *= frame.opacity;
    }
    if (filter) extension = extensionOf(animation, time);
  }
  return { scaleX: map[0], scaleY: map[3], x: map[4], y: map[5], alpha, extension };
}
