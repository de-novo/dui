// Animations of UIKit that the application holds, turns around or lets go on, and transitions that
// a finger drives (source model §9). UIKit then starts the way anew, `shown` of it being done: a
// curve goes on from where it has that value, and a spring takes the rest of the way. The laws
// were measured with scripts/platforms/uikit-motion-host/Running.swift.
import { curveOf } from "./motion-curves.mjs";
import { dampedFrequency, springAt } from "./motion-springs.mjs";
import { gap, isNode, numberOf, own, ruleOf } from "./motion-table.mjs";
import { thinned } from "./motion-thin.mjs";

const clean = (record) => Object.fromEntries(Object.entries(record).filter(([, value]) => value !== undefined));

const POINTS = {
  linear: [0, 0, 1, 1],
  cubicBezier: ({ points }) => points,
};

/** A value of a Bézier curve from 0 to 1 with the handles `one` and `two`. */
const along = (one, two, at) => 3 * one * at * (1 - at) ** 2 + 3 * two * at ** 2 * (1 - at) + at ** 3;

/** The output of a rising curve at `share`, or with `back` the share at which it has that output. */
export function valueOf(easing = { kind: "linear" }, share, back = false) {
  const form = own(POINTS, easing.kind) ?? gap("runningCurve");
  const [x1, y1, x2, y2] = typeof form === "function" ? form(easing) : form;
  const [given, wanted] = back ? [[y1, y2], [x1, x2]] : [[x1, x2], [y1, y2]];
  let [low, high] = [0, 1];
  for (let step = 0; step < 50; step++) {
    const middle = (low + high) / 2;
    if (along(...given, middle) < share) low = middle;
    else high = middle;
  }
  return along(...wanted, low);
}

/** What no one sees of a way, and the steps in which a spring is looked at. */
const SEEN = 0.0005;
const STEPS = 400;

/** A spring that takes the rest of the way, with its damping ratio, in the time that is left. */
function springOn({ mass = 1, stiffness, damping }, { shown, seconds, reversed }) {
  const ratio = damping / (2 * Math.sqrt(stiffness * mass));
  if (!(ratio > 0) || ratio > 1 + 1e-6) gap("dampedDuration");
  const speed = dampedFrequency(seconds, Math.min(ratio, 1));
  const unit = { mass: 1, stiffness: speed ** 2, damping: 2 * Math.min(ratio, 1) * speed };
  const goal = reversed ? 0 : 1;
  const rows = Array.from({ length: STEPS + 1 }, (_, step) => [step / STEPS, goal + springAt(unit, shown - goal, 0, (step * seconds) / STEPS).place]);
  rows[STEPS][1] = goal;
  return { durationMs: seconds * 1000, easing: { kind: "points", points: thinned(rows, SEEN).map(([input, output]) => ({ input, output })) }, fill: "both" };
}

/** The rest of a way of which the share `shown` is done. A curve takes `whole` seconds from its
 * start to its end, and a spring those that are `left`. */
function goesOn(easing, { shown, whole, left, reversed }) {
  if (easing?.kind === "spring") return springOn(easing, { shown, seconds: left, reversed });
  const from = valueOf(easing, shown, true);
  const passed = reversed ? 1 - from : from;
  return clean({ delayMs: 0 - passed * whole * 1000, durationMs: whole * 1000, easing, direction: reversed ? "reverse" : undefined, fill: "both" });
}

const held = (share, durationMs, easing) => clean({ delayMs: 0 - share * durationMs, durationMs, easing, fill: "both", paused: true });

/** A way that stands at a share the running application has: `progress` names it, or for a tilt
 * the axis of the device, where 0 is one looked at from the front. */
export function stillTiming({ platform, rule, values }) {
  const axis = rule.axes && (own(rule.axes, String(values.type).replace(/^.*\./, "")) ?? gap("A motion value is not known", "type"));
  const share = axis ? (numberOf(platform, values[rule.tilt]?.[axis] ?? 0, rule.tilt) + 1) / 2 : numberOf(platform, values[rule.progress], rule.progress);
  return { timing: held(share, 1000), ...(rule.adds ? { additive: true } : {}) };
}

/** A zoom of a scroll view, whose length follows from how much larger or smaller it gets. */
export function zoomTiming({ platform, rule, values }, timing) {
  const [from, to] = [rule.from, rule.to].map((name) => numberOf(platform, values[name], name));
  if (!(from > 0 && to > 0)) gap("A motion value is not known", rule.to);
  return { timing: { ...timing, durationMs: Math.min(rule.least + rule.each * Math.abs(Math.log(to / from)), rule.most) } };
}

/** The curve or spring that an argument of the call names. */
const timingFrom = (platform, value, timingOf) => (isNode(value) && ruleOf(platform, "timings", value.type) ? timingOf(platform, value).timing.easing : curveOf(platform, value));

/** The state of a `UIViewPropertyAnimator` as the application has set it, with its own `timing`:
 * nothing for one that only started. */
export function animatorState(platform, values, timing, timingOf) {
  const { fractionComplete, scrubsLinearly = true, isReversed: reversed = false, isRunning = true, durationFactor = 0, timingParameters, finalPosition } = values;
  if (finalPosition !== undefined && !String(finalPosition).endsWith("current")) return { delayMs: 0, durationMs: 0, fill: "both", ...(String(finalPosition).endsWith("start") ? { direction: "reverse" } : {}) };
  if (fractionComplete === undefined) return undefined;
  if (timing.durationMs === undefined) gap("runningCurve");
  const [share, factor] = [numberOf(platform, fractionComplete, "fractionComplete"), numberOf(platform, durationFactor, "durationFactor")];
  if (!isRunning || finalPosition !== undefined) return held(share, timing.durationMs, scrubsLinearly ? undefined : timing.easing);
  const seconds = timing.durationMs / 1000;
  const rest = reversed ? share : 1 - share;
  const next = timingParameters === undefined ? timing.easing : timingFrom(platform, timingParameters, timingOf);
  return goesOn(next, { shown: scrubsLinearly ? share : valueOf(timing.easing, share), whole: factor && rest ? (factor * seconds) / rest : seconds, left: (factor || rest) * seconds, reversed });
}

/** A transition that the finger drove to `percentComplete`. When it lets go, `finishes` says
 * where to: a property animator keeps its curve or takes `timingCurve`; for any other animation
 * UIKit uses a spring without a swing or the `completionCurve`. */
export function drivenTiming({ platform, rule, values }, timingOf) {
  const { timing } = timingOf(platform, values[rule.of] ?? gap("The animation of the transition is not known"));
  if (timing.durationMs === undefined) gap("runningCurve");
  const isAnimator = String(values[rule.of].type).endsWith(rule.animator);
  const share = numberOf(platform, values.percentComplete, "percentComplete");
  if (values.finishes === undefined) return { timing: held(share, timing.durationMs, isAnimator ? undefined : timing.easing) };
  const reversed = values.finishes === false;
  const seconds = timing.durationMs / 1000 / numberOf(platform, values.completionSpeed, "completionSpeed");
  const chosen = isAnimator ? values.timingCurve : values.completionCurve;
  const next = chosen !== undefined ? timingFrom(platform, chosen, timingOf) : isAnimator ? timing.easing : { kind: "spring", mass: 1, stiffness: 1, damping: 2 };
  return { timing: goesOn(next, { shown: isAnimator ? share : valueOf(timing.easing, share), whole: seconds, left: (reversed ? share : 1 - share) * seconds, reversed }) };
}

/** What the application animates beside a transition of the screen takes its timing: that of the
 * animation the application gives the transition, or of UIKit's own for the name of one. */
export function besideTiming({ platform, rule, values }, timingOf) {
  const transition = values[rule.of] ?? gap("The animation of the transition is not known");
  const spec = isNode(transition) ? transition : (rule.timings[transition] ?? ruleOf(platform, "transitions", transition)?.defaults?.$spec);
  return { timing: timingOf(platform, spec ?? gap("The animation of the transition is not known", transition)).timing };
}
