// The content of a UIKit scroll view past its edge or its zoom limits (source model §9): how far
// fingers move it there, and its way back. Measured with scripts/platforms/uikit-simulator-host.
import { gap, motion } from "./motion-table.mjs";
import { partTrack } from "./motion-tracks.mjs";

// Keep the application timing callback for the return from a pinch.
export function bounceMotion(platform, values, fact, backInto) {
  if (fact.pinch) return pinchMotion(platform, values, fact, backInto);
  const { impact, trigger = { kind: "gesture" } } = fact;
  if (!impact) gap("The speed that the edge takes up is known only in playback");
  const { side, length, pulled, velocity, isHeld, fits } = impact;
  const { bounce, bounces, bouncesHorizontally, bouncesVertically, alwaysBounceHorizontal, alwaysBounceVertical } = values;
  const plan = motion({ solve: { sample: "bounce" } }, {
    side, length, pulled, velocity, isHeld, fits, bounce, bounces,
    bouncesHorizontally, bouncesVertically, alwaysBounceHorizontal, alwaysBounceVertical,
  });
  if (!plan) return [];
  return [{ trigger, timing: plan.timing, tracks: [partTrack(platform, { part: "translate" }, plan.frames, "px")] }];
}

function pinchMotion(platform, values, { pinch, trigger = { kind: "gesture" } }, backInto) {
  const { minimumZoomScale: smallest, maximumZoomScale: largest, bouncesZoom: bounces } = values;
  const { scale, drawn, isHeld } = pinch;
  const { shown, goal, frames } = motion({ solve: { sample: "pinch" } }, { scale, drawn, isHeld, smallest, largest, bounces });
  const timing = goal === shown ? { durationMs: 0 } : backInto(shown, goal);
  return [{ trigger, timing: { ...timing, fill: "both" }, tracks: [partTrack(platform, { part: "scale" }, frames)] }];
}
