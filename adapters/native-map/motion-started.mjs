// Values that the application starts, snaps, stops or seeks, and transitions that it drives by
// changing a state (source model §9). The call and its arguments are in the source; what surrounds
// it comes with the fact: `values` has the value before the call and the one it goes to (the two
// states of a transition, the anchors of a draggable box, the offsets of a drawer), `startsAfterMs`
// says when the application calls, `stopsAfterMs` when it stops the animation that `running` starts,
// and `velocity` how fast the value moves when it starts, in its own units per second. The
// `starts` table of rules/input/motion.v1.json says what each call does. Measured with
// scripts/platforms/compose-host/src/main/kotlin/Started.kt.
import { ballistic } from "./motion-ballistic.mjs";
import { springAt } from "./motion-springs.mjs";
import { thinned } from "./motion-thin.mjs";
import { gap, isRecord, numberOf, own, ruleOf } from "./motion-table.mjs";
import { timingOf } from "./motion-timing.mjs";

/** The steps in which the end of a spring is looked for, and what no one sees of its way. */
const LOOK_SECONDS = 1e-4;
const ROW_SECONDS = 1e-4;
const SEEN = 0.000005;

const clean = (record) =>
  Object.fromEntries(Object.entries(record).filter(([, value]) => value !== undefined));

/** How far from its goal the swing of a spring can still be after `seconds`, for a start one away
 * with `speed`: the largest value the place can have from then on. */
function reach({ mass, stiffness, damping }, speed, seconds) {
  const slowed = damping / (2 * mass);
  const square = stiffness / mass - slowed ** 2;
  if (square > 0)
    return Math.exp(-slowed * seconds) * Math.hypot(1, (slowed - speed) / Math.sqrt(square));
  return Math.abs(springAt({ mass, stiffness, damping }, -1, speed, seconds).place);
}

/** When a spring ends whose reach is within `threshold` of the goal. */
function restSeconds(spring, share, threshold) {
  const near = threshold / Math.abs(share.distance);
  if (!(spring.damping > 0)) gap("A spring without damping never comes to rest");
  let seconds = 0;
  while (reach(spring, share.speed, seconds) >= near) seconds += LOOK_SECONDS;
  return seconds;
}

/** A spring that Compose ends once the reach of its swing is within `threshold` of the goal, as
 * the share of the way it has done: Compose estimates its length by that reach (SpringEstimation.kt,
 * https://android.googlesource.com/platform/frameworks/support/+/androidx-main/compose/animation/animation-core/src/commonMain/kotlin/androidx/compose/animation/core/SpringEstimation.kt). */
function resting(spring, share, threshold, atLeast = 0) {
  const seconds = Math.max(restSeconds(spring, share, threshold), atLeast);
  const steps = Math.max(1, Math.ceil(seconds / ROW_SECONDS));
  const rows = Array.from({ length: steps + 1 }, (_, step) => [
    step / steps,
    1 + springAt(spring, -1, share.speed, (step * seconds) / steps).place,
  ]);
  rows[steps][1] = 1;
  return {
    durationMs: seconds * 1000,
    easing: {
      kind: "points",
      points: thinned(rows, SEEN).map(([input, output]) => ({ input, output })),
    },
  };
}

/** The ends of the change, which only the application has. */
function endsOf(fact) {
  const { from, to } = fact.values ?? {};
  if (from === undefined || to === undefined) gap("startedValues");
  return { from: numberOf(fact.platform, from, "from"), to: numberOf(fact.platform, to, "to") };
}

/** The spec that moves the value: an argument of the call, the spec of the animation that the call
 * drives, or the call's own default. */
function specOf(fact, rule) {
  const given = rule.spec === undefined ? undefined : fact.arguments?.[rule.spec];
  const spec = given ?? fact.spec ?? rule.default;
  if (spec === undefined || spec === null)
    gap("The call needs an animation spec, which the source does not give", fact.call);
  return typeof spec === "string" ? { type: spec } : spec;
}

/** The timing of a change from `from` to `to`, with the end of a spring where Compose ends it. */
function changeTiming(fact, rule, ends) {
  const { timing, frames } = timingOf(fact.platform, specOf(fact, rule));
  if (frames) gap("startedFrames");
  const distance = ends.to - ends.from;
  const { easing } = timing;
  if (easing?.kind !== "spring")
    return { ...timing, ...(fact.velocity ? gap("startedVelocity") : {}) };
  const threshold = specOf(fact, rule).arguments?.visibilityThreshold ?? rule.threshold;
  if (threshold === undefined || distance === 0)
    return {
      ...timing,
      easing: clean({ ...easing, velocity: fact.velocity ? fact.velocity / distance : undefined }),
    };
  const share = { distance, speed: (fact.velocity ?? 0) / distance };
  const near = numberOf(fact.platform, threshold, "visibilityThreshold");
  return { ...timing, ...resting(easing, share, near, togetherSeconds(fact, rule, easing, near)) };
}

/** The values that one animation moves together end with the last of them: Compose ends a value
 * of several dimensions when each of them is within the threshold (VectorizedSpringSpec,
 * https://android.googlesource.com/platform/frameworks/support/+/androidx-main/compose/animation/animation-core/src/commonMain/kotlin/androidx/compose/animation/core/VectorizedAnimationSpec.kt).
 * `together` has the distances of all of them, which the call's arguments give. */
function togetherSeconds(fact, rule, spring, near) {
  if (rule.together === undefined) return 0;
  if (!Array.isArray(fact.together)) gap(rule.together, fact.call);
  for (const name of rule.specs ?? [])
    if (fact.arguments?.[name] !== undefined) gap("together", name);
  const distances = fact.together.map((distance) => Math.abs(numberOf(fact.platform, distance, "together")));
  return Math.max(0, ...distances.filter((distance) => distance > 0).map((distance) => restSeconds(spring, { distance, speed: 0 }, near)));
}

const track = (fact, { from, to }) => ({ property: fact.input, from, to });
const later = (timing, fact) =>
  clean({ ...timing, delayMs: (timing.delayMs ?? 0) + (fact.startsAfterMs ?? 0) || undefined });

/** The value goes to its new one by the spec. */
function goes(fact, rule) {
  const ends = endsOf(fact);
  return {
    timing: later({ ...changeTiming(fact, rule, ends), fill: "both" }, fact),
    ...track(fact, ends),
  };
}

/** A pager goes to a page by the spec, from a page at most as many pages away as show at once:
 * a page three or more away out of view is first jumped to that distance
 * (PagerState.animateScrollToPage, https://android.googlesource.com/platform/frameworks/support/+/androidx-main/compose/foundation/foundation/src/commonMain/kotlin/androidx/compose/foundation/pager/PagerState.kt).
 * `values` are pages, `pageSize` is a page with its spacing in the unit of the input and
 * `visiblePages` how many show. */
function pages(fact, rule) {
  const { from, to } = endsOf(fact);
  if (fact.pageSize === undefined || fact.visiblePages === undefined) gap("pagerLayout");
  const size = numberOf(fact.platform, fact.pageSize, "pageSize");
  const visible = numberOf(fact.platform, fact.visiblePages, "visiblePages");
  const first = Math.floor(from);
  const last = first + visible - 1;
  const forward = to > first;
  const away = (forward ? to > last : to < first) && Math.abs(to - first) >= rule.jumpsFrom;
  const start = !away ? from : forward ? Math.max(to - visible, first) : Math.min(to + visible, first);
  const fraction = numberOf(fact.platform, fact.arguments?.[rule.fraction] ?? 0, rule.fraction);
  return goes({ ...fact, values: { from: start * size, to: (to + fraction) * size } }, rule);
}

/** The value has its new one at once. */
function snaps(fact) {
  const ends = endsOf(fact);
  return { timing: later({ durationMs: 0, fill: "both" }, fact), ...track(fact, ends) };
}

/** The animation that `running` starts stops after `stopsAfterMs` and holds the value it has then. */
function stops(fact) {
  if (!isRecord(fact.running)) gap("The animation that the call stops is not known", fact.call);
  if (fact.stopsAfterMs === undefined) gap("startedStop");
  const run = startedRun({ platform: fact.platform, input: fact.input, ...fact.running });
  const { delayMs = 0, durationMs } = run.timing;
  if (durationMs === undefined)
    gap("A spring that the application stops needs the threshold where it would end");
  const done = (fact.stopsAfterMs - delayMs) / durationMs;
  return done >= 1
    ? run
    : { ...run, timing: { ...run.timing, iterations: Math.max(done, 0), fill: "both" } };
}

/** A transition the application holds at `fraction` of its way. */
function seeks(fact, rule) {
  const fraction = numberOf(
    fact.platform,
    fact.arguments?.[rule.fraction] ?? gap("startedFraction"),
    rule.fraction,
  );
  const run = goes({ ...fact, startsAfterMs: undefined }, rule);
  const { durationMs } = run.timing;
  if (durationMs === undefined)
    gap("A spring that the application seeks needs the threshold where it would end");
  return { ...run, timing: { ...run.timing, delayMs: -fraction * durationMs, paused: true } };
}

/** A held transition goes on from `fraction` of its way, by its own clock, or with `animationSpec`
 * as the fraction of the way by that spec. */
function seeksOn(fact, rule) {
  const fraction = numberOf(fact.platform, fact.fraction ?? gap("startedFraction"), "fraction");
  const run = goes({ ...fact, startsAfterMs: undefined }, { ...rule, spec: undefined });
  const { durationMs, easing } = run.timing;
  if (durationMs === undefined)
    gap("A spring that the application seeks needs the threshold where it would end");
  const along = fact.arguments?.[rule.spec];
  if (along === undefined || along === null)
    return { ...run, timing: later({ ...run.timing, delayMs: -fraction * durationMs }, fact) };
  if (easing !== undefined)
    gap("A transition that seeks on by a spec of its own has a curve inside a curve");
  const { timing } = timingOf(fact.platform, along);
  if (timing.easing?.kind === "spring")
    gap("A transition that seeks on by a spring has a curve inside a curve");
  const from = run.from + (run.to - run.from) * fraction;
  return { ...run, from, timing: later({ ...timing, fill: "both" }, fact) };
}

/** A fling goes on from the speed of the finger by the decay of the spec, and the decay says how
 * far it goes. */
function flings(fact, rule) {
  if (fact.velocity === undefined) gap("flingSpeed");
  if (fact.values?.from === undefined) gap("startedValues");
  const spec = specOf(fact, rule);
  const { timing, distance } = timingOf(fact.platform, { ...spec, arguments: { ...spec.arguments, initialVelocity: fact.velocity } });
  if (distance === undefined) gap("The spec of a fling is not a decay", spec.type);
  const from = numberOf(fact.platform, fact.values.from, "from");
  return { timing: later({ ...timing, fill: "both" }, fact), property: fact.input, from, to: from + distance };
}

const MOVES = {
  goes,
  snaps,
  stops,
  seeks,
  seeksOn,
  flings,
  pages,
  ballistic: (fact, rule) => ballistic(fact, rule, (name) => ruleOf(fact.platform, "starts", name) ?? gap("The physics is not known", name)),
};

function startedRun(fact) {
  const rule =
    ruleOf(fact.platform, "starts", fact.call) ?? gap("The call is not known", fact.call);
  if (typeof rule.open === "string") gap(rule.open, fact.call);
  if (rule.applied !== undefined && fact.input === undefined) gap(rule.applied, fact.call);
  if (rule.inView !== undefined && fact.inView !== true) gap(rule.inView, fact.call);
  const move = own(MOVES, rule.moves) ?? gap("The call is not known", fact.call);
  return move(fact, rule);
}

/** The animation of one started value. `tracksOf` makes the tracks of the model from two ends. */
export function startedMotion(fact, tracksOf) {
  const { timing, property, from, to, frames: through } = startedRun(fact);
  const frames = through ?? [
    { offset: 0, value: from },
    { offset: 1, value: to },
  ];
  return [
    {
      trigger: fact.trigger ?? { kind: "change" },
      timing,
      tracks: tracksOf({ ...fact, input: property }, frames),
    },
  ];
}
