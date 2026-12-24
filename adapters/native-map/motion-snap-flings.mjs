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
import { restSeconds, springAt } from "./motion-springs.mjs";
import { gap, numberOf } from "./motion-table.mjs";
import { timingOf } from "./motion-timing.mjs";

/** The share of its way a curve of points has done at `share` of its time, and its slope there:
 * Compose reads its fling from such a table in straight lines. */
function along(points, share) {
  if (share >= 1) return { done: 1, slope: 0 };
  const next = points.findIndex(({ input }) => input > share);
  const [low, high] = [points[next - 1], points[next]];
  const slope = (high.output - low.output) / (high.input - low.input);
  return { done: low.output + (share - low.input) * slope, slope };
}

/** The place of the decay `ms` after its start, and its speed per second: a fling read from a
 * table, or a speed that falls in proportion to itself (FloatExponentialDecaySpec). */
export function decayAt({ distance, timing }, ms) {
  if (timing.easing?.kind === "decay") {
    const left = Math.exp((-timing.easing.rate * ms) / 1000);
    return { place: distance * (1 - left), speed: distance * timing.easing.rate * left };
  }
  const { done, slope } = along(timing.easing.points, ms / timing.durationMs);
  return { place: distance * done, speed: (distance * slope * 1000) / timing.durationMs };
}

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

/** The decay toward the place short of its end, frame by frame: the frames it shows, where it is
 * cut and the speed there. */
function approach(fact, rule, layout, frames) {
  const still = { ms: 0, place: layout.from, shown: layout.from, speed: layout.velocity, show: shower(rule, layout.from) };
  if (layout.velocity === 0) return still;
  const spec = specOf(fact, rule.decaySpec, rule.decay);
  const decay = timingOf(fact.platform, { ...spec, arguments: { ...spec.arguments, initialVelocity: layout.velocity } });
  if (!["points", "decay"].includes(decay.timing.easing?.kind)) gap("The decay of the approach is not one whose place is known at each frame", spec.type);
  const short = layout.pager
    ? pagerShort(fact, rule, layout, decay.distance)
    : Math.max(Math.abs(decay.distance) - Math.trunc(layout.itemSize), 0) * Math.sign(decay.distance);
  if (short === 0) return still;
  const show = shower(rule, layout.from);
  for (let ms = layout.frameMs; ; ms += layout.frameMs) {
    const { place, speed } = decayAt(decay, ms);
    const cut = Math.abs(place) >= Math.abs(short);
    const at = layout.from + (cut ? short : place);
    const shown = show(at);
    frames.push([ms, shown]);
    if (cut) return { ms, place: at, shown, speed, show };
  }
}

/** The place that the content shows at each frame, from the place it has. A lazy layout shows whole pixels: it moves by
 * the change rounded once it is more than half a pixel and keeps the rest for later
 * (LazyListState.onScroll,
 * https://android.googlesource.com/platform/frameworks/support/+/androidx-main/compose/foundation/foundation/src/commonMain/kotlin/androidx/compose/foundation/lazy/LazyListState.kt),
 * and the place where it snaps is measured from the items as they are shown. */
function shower(rule, from) {
  if (!rule.whole) return (place) => place;
  let shown = Math.round(from);
  return (place) => {
    const pending = place - shown;
    if (Math.abs(pending) > 0.5) shown += Math.round(pending);
    return shown;
  };
}

/** How far the spring goes: to the snap point next in the way of `speed`, or the nearest one for a
 * speed under `minFlingDp`; none if there is no such point. */
function snapOffset(rule, layout, place, speed) {
  const offsets = layout.points.map((point) => point - place);
  const lower = Math.max(-Infinity, ...offsets.filter((offset) => offset <= 0));
  const upper = Math.min(Infinity, ...offsets.filter((offset) => offset >= 0));
  const slow = Math.abs(speed) < rule.minFlingDp * layout.density;
  const chosen = slow ? (Math.abs(upper) <= Math.abs(lower) ? upper : lower) : speed > 0 ? upper : lower;
  return Number.isFinite(chosen) ? chosen : 0;
}

/** The spring from the end of the approach to the snap point, frame by frame, stopped at the
 * point if it would swing past it. */
function settle(fact, rule, layout, start, frames) {
  const distance = layout.pager ? pagerBound(fact, rule, layout, start.shown, start.speed) : snapOffset(rule, layout, start.shown, start.speed);
  if (distance === 0) return;
  springFrames(fact, specOf(fact, rule.snapSpec, rule.snap), rule.threshold, { ...start, distance, frameMs: layout.frameMs }, frames);
}

/** A spring of `spec` that goes `distance` from where `start` left the content, with its speed,
 * frame by frame, stopped at its end if it would swing past it. */
export function springFrames(fact, spec, threshold, { ms: startMs, place, speed, show = (at) => at, distance, frameMs }, frames) {
  const { easing } = timingOf(fact.platform, spec).timing;
  if (easing?.kind !== "spring") gap("The way to the snap point is not a spring", spec?.type);
  const share = { distance, speed: speed / distance };
  const near = numberOf(fact.platform, spec.arguments?.visibilityThreshold ?? threshold, "visibilityThreshold");
  const endMs = 1000 * restSeconds(easing, share, near);
  for (let ms = frameMs; ; ms += frameMs) {
    const done = ms >= endMs ? 1 : 1 + springAt(easing, -1, share.speed, ms / 1000).place;
    const stops = done >= 1;
    frames.push([startMs + ms, show(place + distance * (stops ? 1 : done))]);
    if (stops) return;
  }
}

/** Keyframes at the times of `frames`, `[ms, value]`. */
export function framed(fact, frames) {
  if (frames.length === 1) frames.push(frames[0]);
  const durationMs = frames.at(-1)[0];
  return {
    timing: { durationMs, fill: "both" },
    property: fact.input,
    frames: frames.map(([ms, value], index) => ({ offset: durationMs ? ms / durationMs : Math.min(index, 1), value })),
  };
}

/** The places of the fling at the frames of the screen, as keyframes. */
export function snapFling(fact, rule) {
  checkProvider(fact, rule);
  const layout = layoutOf(fact, rule);
  const frames = [[0, layout.from]];
  settle(fact, rule, layout, approach(fact, rule, layout, frames), frames);
  return framed(fact, frames);
}
