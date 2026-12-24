// The speed of a gesture that an application hands a shared element of Compose before the
// screens change (SharedContentState.prepareTransitionWithInitialVelocity, source model §9). The
// element's box moves by an offset that starts at 0 with that speed and a spring brings back:
// SharedElement.updateExitVelocity starts it at once, and once the transition runs the spring of
// the incoming bounds takes it over. Compose reads that spec before the application's bounds
// transform has given its own, so the spring is always the default bounds spring, critically damped
// at a stiffness of 400, ending within `Offset.VisibilityThreshold` (measured in
// fixtures/native-motion/compose-started.json with the Compose host's SharedMomentum.kt).
// https://android.googlesource.com/platform/frameworks/support/+/androidx-main/compose/animation/animation/src/commonMain/kotlin/androidx/compose/animation/SharedElement.kt
//
// The fact has the speed along its `input` in `velocity`, px/s, and the `frameMs` of the screen.
import { framed } from "./motion-snap-flings.mjs";
import { springAt } from "./motion-springs.mjs";
import { gap, numberOf } from "./motion-table.mjs";

/** The steps in which the end of the spring is looked for, in seconds. */
const LOOK = 1e-4;

/** When a spring that starts at its goal with `speed` ends: the last time its place is `near`
 * away, as Compose estimates it, in whole milliseconds (SpringEstimation.kt). */
function endMs(spring, speed, near) {
  let seconds = 0;
  let farthest = 0;
  for (;;) {
    seconds += LOOK;
    const { place } = springAt(spring, 0, speed, seconds);
    farthest = Math.max(farthest, Math.abs(place));
    if (farthest >= near && Math.abs(place) < near) return Math.floor(seconds * 1000);
    if (seconds > 60) gap("The spring of the handed speed does not come to rest");
  }
}

/** The offset at the frames of the screen, as keyframes from 0 back to 0. */
export function momentum(fact, rule) {
  if (fact.velocity === undefined) gap("flingSpeed");
  if (fact.frameMs === undefined) gap("The frames of the screen are not given as `frameMs`");
  const speed = numberOf(fact.platform, fact.velocity, "velocity");
  const frameMs = numberOf(fact.platform, fact.frameMs, "frameMs");
  const spring = { mass: 1, stiffness: rule.stiffness, damping: 2 * rule.dampingRatio * Math.sqrt(rule.stiffness) };
  if (speed === 0) return framed(fact, [[0, 0]]);
  const end = endMs(spring, speed, rule.threshold);
  const frames = [];
  for (let ms = 0; ; ms += frameMs) {
    const done = ms >= end;
    frames.push([ms, done ? 0 : springAt(spring, 0, speed, ms / 1000).place]);
    if (done) return framed(fact, frames);
  }
}
