// Where a box that drags between anchors goes once the finger lets go (Compose's
// AnchoredDraggable, source model §9).
// https://android.googlesource.com/platform/frameworks/support/+/androidx-main/compose/foundation/foundation/src/commonMain/kotlin/androidx/compose/foundation/gestures/AnchoredDraggable.kt
//
// The fling of AnchoredDraggableDefaults picks an anchor and snaps there by its spec. Without a
// speed it picks the nearest anchor. At 125 dp/s or more it picks the next one the way it goes.
// Slower, it goes on to the next one once it is past the positional threshold of the way between
// the two (half of it by default), and back otherwise. animateToWithDecay goes to its target by
// the decay when the decay would reach it, and stops there at the frame it passes it. Otherwise,
// or against the speed, it goes by the snap spec. The fact has the place in `values.from` (and
// the target in `values.to` for animateToWithDecay), the speed in `velocity`, the `anchors` in
// order, and the `density` and `frameMs` of the screen.
import { decayAt, framed, specOf, springFrames } from "./motion-snap-flings.mjs";
import { gap, numberOf } from "./motion-table.mjs";
import { timingOf } from "./motion-timing.mjs";

/** The index of the anchor nearest `place`, the last one of equal distance; or only those the way
 * of `upwards`, or the last anchor when there is none that way (DefaultDraggableAnchors). */
function closest(anchors, place, upwards) {
  let [index, best] = [-1, Infinity];
  anchors.forEach((anchor, at) => {
    const delta = upwards === undefined ? Math.abs(place - anchor) : upwards ? anchor - place : place - anchor;
    const distance = delta < 0 ? Infinity : delta;
    if (distance <= best) [index, best] = [at, distance];
  });
  return anchors[index];
}

/** The anchor that the fling goes to (computeTarget). */
function targetOf(fact, rule, { from, velocity, anchors, density }) {
  if (velocity === 0) return closest(anchors, from);
  if (Math.abs(velocity) >= rule.minFlingDp * density) return closest(anchors, from, velocity > 0);
  const given = fact.arguments?.[rule.positional];
  if (given !== undefined && given !== rule.positionalDefault) gap("A positional threshold of the application decides where the box goes", given?.type ?? given);
  const [left, right] = [closest(anchors, from, false), closest(anchors, from, true)];
  const threshold = Math.abs(left - right) * rule.half;
  const forward = velocity > 0;
  const past = Math.abs((forward ? left : right) - from) >= threshold;
  return past === forward ? right : left;
}

/** The facts of the box and the screen. */
function factsOf(fact, needsAnchors) {
  if (fact.velocity === undefined) gap("flingSpeed");
  if (fact.values?.from === undefined) gap("startedValues");
  if (needsAnchors && !Array.isArray(fact.anchors)) gap("anchoredLayout");
  if (fact.frameMs === undefined || fact.density === undefined) gap("snapFrames");
  const number = (value, name) => numberOf(fact.platform, value, name);
  return {
    from: number(fact.values.from, "from"),
    velocity: number(fact.velocity, "velocity"),
    anchors: needsAnchors ? fact.anchors.map((anchor) => number(anchor, "anchors")) : [],
    density: number(fact.density, "density"),
    frameMs: number(fact.frameMs, "frameMs"),
  };
}

/** The way to `to` by the snap spec: a spring takes the speed and stops at the target, a spec of
 * its own length does not take it. */
function snapped(fact, spec, threshold, box, to) {
  if (to === box.from) return framed(fact, [[0, box.from]]);
  const { timing } = timingOf(fact.platform, spec);
  if (timing.easing?.kind !== "spring")
    return { timing: { ...timing, fill: "both" }, property: fact.input, from: box.from, to };
  const frames = [[0, box.from]];
  springFrames(fact, spec, threshold, { ms: 0, place: box.from, speed: box.velocity, distance: to - box.from, frameMs: box.frameMs }, frames);
  return framed(fact, frames);
}

/** The fling of AnchoredDraggableDefaults. */
export function anchoredFling(fact, rule) {
  const box = factsOf(fact, true);
  return snapped(fact, specOf(fact, rule.snapSpec, rule.snap), rule.threshold, box, targetOf(fact, rule, box));
}

/** animateToWithDecay: the decay to the target when it reaches it, the snap spec otherwise. */
export function decaysTo(fact, rule) {
  const box = factsOf(fact, false);
  if (fact.values.to === undefined) gap("startedValues");
  const to = numberOf(fact.platform, fact.values.to, "to");
  const snap = () => snapped(fact, specOf(fact, rule.snapSpec, rule.snap), rule.threshold, box, to);
  if (to === box.from || box.velocity === 0 || box.velocity * (to - box.from) < 0) return snap();
  const spec = specOf(fact, rule.decaySpec, rule.decay);
  const decay = timingOf(fact.platform, { ...spec, arguments: { ...spec.arguments, [rule.velocity]: box.velocity } });
  if (decay.distance === undefined) gap("The spec of a fling is not a decay", spec.type);
  if (Math.abs(decay.distance) < Math.abs(to - box.from)) return snap();
  const frames = [[0, box.from]];
  for (let ms = box.frameMs; ; ms += box.frameMs) {
    const place = box.from + decayAt(decay, ms).place;
    const passes = box.velocity > 0 ? place >= to : place <= to;
    frames.push([ms, passes ? to : place]);
    if (passes) return framed(fact, frames);
  }
}
