// A fling that snaps to an item (Compose's SnapFlingBehavior, source model §9). The decay of the
// fling goes toward a place one average item short of where it would end. At the first frame of
// the screen past that place, a spring takes the content on from there with the speed of that
// frame, to the snap point next in the way it goes (the nearest one for a slow speed), and stops
// there rather than swing past. Compose decides both steps at the frames of the screen, so the
// places at those frames are the keyframes. A lazy layout shows whole pixels, so the keyframes are
// the places it shows, and the spring goes as far as the snap point is from the place shown.
// https://android.googlesource.com/platform/frameworks/support/+/androidx-main/compose/foundation/foundation/src/commonMain/kotlin/androidx/compose/foundation/gestures/snapping/SnapFlingBehavior.kt
//
// The fact has the place in `values.from`, the speed of the finger in `velocity`, the average size
// of the items in view in `itemSize`, the places of the content at which an item sits at the snap
// position in `snapPoints`, and the `density` and `frameMs` of the screen.
import { pagePoints, pagerBound, pagerOf, pagerShort } from "./motion-pager-snaps.mjs";
import { gap, motion, numberOf } from "./motion-table.mjs";
import { timingOf } from "./motion-timing.mjs";

const sample = (sample, values) => motion({ solve: { sample } }, values);

/** A spec that the call takes, or the one it has without it. */
export function specOf(fact, name, fallback) {
  const given = name === undefined ? undefined : fact.arguments?.[name];
  return typeof given === "string" ? { type: given } : (given ?? fallback);
}

/** The provider that says where the fling snaps: one of the lazy layouts, whose rules are known. */
function checkProvider(fact, rule) {
  if (rule.provider === undefined) return;
  const given = fact.arguments?.[rule.provider];
  const name = typeof given === "string" ? given : given?.type;
  if (!rule.providers.includes(name)) gap("snapProvider", name);
}

/** The facts of the layout and the screen that the fling needs. */
function layoutOf(fact, rule) {
  if (fact.velocity === undefined) gap("flingSpeed");
  if (fact.values?.from === undefined) gap("startedValues");
  const pager = rule.kind === "pager" ? pagerOf(fact) : undefined;
  if (!pager && (fact.itemSize === undefined || !Array.isArray(fact.snapPoints))) gap("snapLayout");
  if (fact.frameMs === undefined || fact.density === undefined) gap("snapFrames");
  const number = (value, name) => numberOf(fact.platform, value, name);
  return {
    from: number(fact.values.from, "from"),
    velocity: number(fact.velocity, "velocity"),
    shownFrom: Math.round(number(fact.values.from, "from")),
    ...(pager ? { pager } : { itemSize: number(fact.itemSize, "itemSize") }),
    points: pager ? pagePoints(pager) : fact.snapPoints.map((point) => number(point, "snapPoints")),
    frameMs: number(fact.frameMs, "frameMs"),
    density: number(fact.density, "density"),
  };
}

// Leave the choice of SDK spec lazy. A stationary fling does not
// need a decay, and a snap already at its destination needs no spring.
function approach(fact, rule, layout) {
  const { from, velocity, points, itemSize, frameMs, density, pager } = layout;
  const input = { from, velocity, points: pager ? undefined : points, itemSize, frameMs, density, pager: !!pager, whole: rule.whole, minFlingDp: rule.minFlingDp };
  if (velocity !== 0) {
    const spec = specOf(fact, rule.decaySpec, rule.decay);
    const decay = timingOf(fact.platform, { ...spec, arguments: { ...spec.arguments, initialVelocity: velocity } });
    if (!["points", "decay"].includes(decay.timing.easing?.kind)) gap("The decay of the approach is not one whose place is known at each frame", spec.type);
    input.decay = { distance: decay.distance, timing: decay.timing };
    if (pager) input.short = pagerShort(fact, rule, layout, decay.distance);
  }
  return sample("approach", input);
}

export function springFrames(fact, spec, threshold, start, frames) {
  const { easing } = timingOf(fact.platform, spec).timing;
  if (easing?.kind !== "spring") gap("The way to the snap point is not a spring", spec?.type);
  const near = numberOf(fact.platform, spec.arguments?.visibilityThreshold ?? threshold, "visibilityThreshold");
  const steps = sample("snap", { ...start, spring: easing, threshold: near });
  for (const step of steps) frames.push(step);
}

export function framed(fact, frames) {
  const run = sample("framed", { frames });
  return { timing: run.timing, property: fact.input, frames: run.frames };
}

export function snapFling(fact, rule) {
  checkProvider(fact, rule);
  const layout = layoutOf(fact, rule);
  const { frames, ...start } = approach(fact, rule, layout);
  const distance = layout.pager ? pagerBound(fact, rule, layout, start.shown, start.speed) : start.distance;
  if (distance !== 0) {
    const spec = specOf(fact, rule.snapSpec, rule.snap);
    springFrames(fact, spec, rule.threshold, { ...start, whole: rule.whole, distance, frameMs: layout.frameMs }, frames);
  }
  return framed(fact, frames);
}
