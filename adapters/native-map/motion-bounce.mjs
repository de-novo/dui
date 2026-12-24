// The content of a UIKit scroll view past its edge or its zoom limits (source model §9): how far
// fingers move it there, and its way back. Measured with scripts/platforms/uikit-simulator-host.
import { sampled } from "./motion-simulations.mjs";
import { gap, own } from "./motion-table.mjs";
import { partTrack } from "./motion-tracks.mjs";

/** The share of its way that the finger moves the content at the edge itself. */
const HOLD = 0.55;
/** The way back, `(away + speed × t) × e^(−RATE × t)`. The distance adds a little to the speed. */
const RATE = 11;
const PULL = 1.15;
/** UIKit puts the content at half points. */
const REST = 0.25;

const SIDES = { top: ["y", 1], bottom: ["y", -1], left: ["x", 1], right: ["x", -1] };
const SWITCH = { x: "bouncesHorizontally", y: "bouncesVertically" };
const ALWAYS = { x: "alwaysBounceHorizontal", y: "alwaysBounceVertical" };

/** Whether the content leaves its edge at all. One that `fits` into the scroll view only does where
 * the application says so. A section of a collection view names all of it with one word. */
function leaves({ bounce, ...values }, axis, fits) {
  const word = String(bounce).split(".").at(-1);
  if (word === "never" || values.bounces === false || values[SWITCH[axis]] === false) return false;
  return !fits || word === "always" || values[ALWAYS[axis]] === true;
}

/** How far the content is past the edge when the finger has come `pulled` past it, both as shares
 * of the length of the scroll view. */
export const pastEdge = (pulled) => 1 - 1 / (pulled * HOLD + 1);

/** The movement of the content for `impact`: the `side` it is past, the `length` of the scroll
 * view, how far the finger `pulled`, and the `velocity` in points a second away from the content
 * at which it let go, or at which a fling came to the edge. One that `isHeld` waits there, and
 * content that `fits` has no more than the scroll view shows. */
export function bounceMotion(platform, values, fact, backInto) {
  if (fact.pinch) return pinchMotion(platform, values, fact, backInto);
  const { impact, trigger = { kind: "gesture" } } = fact;
  if (!impact) gap("The speed that the edge takes up is known only in playback");
  const { side, length, pulled = 0, velocity = 0, isHeld, fits } = impact;
  const [axis, sign] = own(SIDES, side) ?? gap("The side is not known", side);
  if (!leaves(values, axis, fits)) return [];
  if (pulled && !length) gap("The length of the scroller that the speed is measured against is not known");
  const away = pulled && pastEdge(pulled) * length;
  const speed = velocity + PULL * away;
  const still = { timing: { durationMs: 0 }, frames: [0, 1].map((offset) => ({ offset, value: away })) };
  const { timing, frames } = isHeld ? still : sampled({ at: (time) => (away + speed * time) * Math.exp(-RATE * time), end: 0 }, REST);
  const keyframes = frames.map(({ offset, value }) => ({ offset, value: { x: 0, y: 0, [axis]: value && sign * value } }));
  return [{ trigger, timing: { ...timing, fill: isHeld ? "both" : "none" }, tracks: [partTrack(platform, { part: "translate" }, keyframes, "px")] }];
}

/** The zoom that shows when the fingers ask for `scale`: past a limit it follows them less and less,
 * and never comes to twice the largest zoom or half the smallest. */
export function pinched(scale, smallest, largest, bounces) {
  if (scale > largest) return bounces ? largest * (2 - largest / scale) : largest;
  if (scale < smallest) return bounces ? smallest / (2 - scale / smallest) : smallest;
  return scale;
}

/** The zoom of the content for a `pinch`: the `scale` that the fingers ask for, held there or let go,
 * for content that is laid out at the scale `drawn`. `backInto` gives the timing of the way back
 * into the limits. */
function pinchMotion(platform, { minimumZoomScale: smallest, maximumZoomScale: largest, bouncesZoom }, { pinch, trigger = { kind: "gesture" } }, backInto) {
  const { scale, drawn = 1, isHeld } = pinch;
  if (!(scale > 0 && drawn > 0)) gap("A motion value is not known", "scale");
  const shown = pinched(scale, smallest, largest, bouncesZoom);
  const goal = isHeld ? shown : Math.min(Math.max(shown, smallest), largest);
  const timing = goal === shown ? { durationMs: 0 } : backInto(shown, goal);
  const keyframes = [shown, goal].map((value, offset) => ({ offset, value: value / drawn }));
  return [{ trigger, timing: { ...timing, fill: "both" }, tracks: [partTrack(platform, { part: "scale" }, keyframes)] }];
}
