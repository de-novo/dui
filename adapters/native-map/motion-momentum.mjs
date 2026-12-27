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
import { gap, motion, numberOf } from "./motion-table.mjs";

export function momentum(fact, rule) {
  if (fact.velocity === undefined) gap("flingSpeed");
  if (fact.frameMs === undefined) gap("The frames of the screen are not given as `frameMs`");
  const speed = numberOf(fact.platform, fact.velocity, "velocity");
  const frameMs = numberOf(fact.platform, fact.frameMs, "frameMs");
  const { stiffness, dampingRatio, threshold } = rule;
  const { timing, frames } = motion({ solve: { sample: "momentum" } }, { speed, frameMs, stiffness, dampingRatio, threshold });
  return { timing, property: fact.input, frames };
}
