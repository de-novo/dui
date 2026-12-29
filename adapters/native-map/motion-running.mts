type Data = Record<string, any>;
import { clock, play } from "./rust.mts";
// Animations of UIKit that the application holds, turns around or lets go on, and transitions that
// a finger drives (source model §9). UIKit then starts the way anew, `shown` of it being done: a
// curve goes on from where it has that value, and a spring takes the rest of the way. The laws
// were measured with scripts/platforms/uikit-motion-host/Running.swift.
import { curveOf } from "./motion-solvers.mts";
import { gap, isNode, motion, numberOf, own, ruleOf } from "./motion-table.mts";

const clean = (record: any) =>
  Object.fromEntries(Object.entries(record).filter(([, value]: any) => value !== undefined));

const POINTS: Data = {
  linear: [0, 0, 1, 1],
  cubicBezier: ({ points }: Data) => points,
};

/** The output of a rising curve at `share`, or with `back` the share at which it has that output. */
export function valueOf(easing: any = { kind: "linear" }, share: number, back: any = false) {
  const form = own(POINTS, easing.kind) ?? gap("runningCurve");
  const [x1, y1, x2, y2] = typeof form === "function" ? form(easing) : form;
  return clock.running_curve(x1, y1, x2, y2, share, back);
}

function springOn(spring: any, { shown, seconds, reversed }: Data) {
  return motion({ solve: "resume" }, { spring, shown, seconds, reversed });
}

/** The rest of a way of which the share `shown` is done. A curve takes `whole` seconds from its
 * start to its end, and a spring those that are `left`. */
function goesOn(easing: any, { shown, whole, left, reversed }: Data) {
  if (easing?.kind === "spring") return springOn(easing, { shown, seconds: left, reversed });
  const from = valueOf(easing, shown, true);

  return clean({
    delayMs: clock.running_delay(from, whole, !!reversed),
    durationMs: play.seconds(whole),
    easing,
    direction: reversed ? "reverse" : undefined,
    fill: "both",
  });
}

const held = (share: number, durationMs: number, easing?: Data) =>
  clean({ delayMs: play.delay(share, durationMs), durationMs, easing, fill: "both", paused: true });

/** A way that stands at a share the running application has: `progress` names it, or for a tilt
 * the axis of the device, where 0 is one looked at from the front. */
export function stillTiming({ platform, rule, values }: Data) {
  const axis =
    rule.axes &&
    (own(rule.axes, String(values.type).replace(/^.*\./, "")) ??
      gap("A motion value is not known", "type"));
  const share = axis
    ? (numberOf(platform, values[rule.tilt]?.[axis] ?? 0, rule.tilt) + 1) / 2
    : numberOf(platform, values[rule.progress], rule.progress);
  return { timing: held(share, 1000), ...(rule.adds ? { additive: true } : {}) };
}

/** A zoom of a scroll view, whose length follows from how much larger or smaller it gets. */
export function zoomTiming({ platform, rule, values }: Data, timing: any) {
  const [from, to] = [rule.from, rule.to].map((name: string) =>
    numberOf(platform, values[name], name),
  );
  if (!(from > 0 && to > 0)) gap("A motion value is not known", rule.to);
  return {
    timing: {
      ...timing,
      durationMs: clock.zoom_duration(from, to, rule.least, rule.each, rule.most),
    },
  };
}

/** The curve or spring that an argument of the call names. */
const timingFrom = (platform: string, value: any, timingOf: any) =>
  isNode(value) && ruleOf(platform, "timings", value.type)
    ? timingOf(platform, value).timing.easing
    : curveOf(platform, value);

/** The state of a `UIViewPropertyAnimator` as the application has set it, with its own `timing`:
 * nothing for one that only started. */
export function animatorState(platform: string, values: Data, timing: any, timingOf: any) {
  const {
    fractionComplete,
    scrubsLinearly = true,
    isReversed: reversed = false,
    isRunning = true,
    durationFactor = 0,
    timingParameters,
    finalPosition,
  } = values;
  if (finalPosition !== undefined && !String(finalPosition).endsWith("current"))
    return {
      delayMs: 0,
      durationMs: 0,
      fill: "both",
      ...(String(finalPosition).endsWith("start") ? { direction: "reverse" } : {}),
    };
  if (fractionComplete === undefined) return undefined;
  if (timing.durationMs === undefined) gap("runningCurve");
  const [share, factor] = [
    numberOf(platform, fractionComplete, "fractionComplete"),
    numberOf(platform, durationFactor, "durationFactor"),
  ];
  if (!isRunning || finalPosition !== undefined)
    return held(share, timing.durationMs, scrubsLinearly ? undefined : timing.easing);
  const seconds = timing.durationMs / 1000;
  const rest = reversed ? share : play.flip(share);
  const next =
    timingParameters === undefined
      ? timing.easing
      : timingFrom(platform, timingParameters, timingOf);
  return goesOn(next, {
    shown: scrubsLinearly ? share : valueOf(timing.easing, share),
    whole: clock.running_whole(seconds, factor, rest),
    left: (factor || rest) * seconds,
    reversed,
  });
}

/** A transition that the finger drove to `percentComplete`. When it lets go, `finishes` says
 * where to: a property animator keeps its curve or takes `timingCurve`; for any other animation
 * UIKit uses a spring without a swing or the `completionCurve`. */
export function drivenTiming({ platform, rule, values }: Data, timingOf: any) {
  const { timing } = timingOf(
    platform,
    values[rule.of] ?? gap("The animation of the transition is not known"),
  );
  if (timing.durationMs === undefined) gap("runningCurve");
  const isAnimator = String(values[rule.of].type).endsWith(rule.animator);
  const share = numberOf(platform, values.percentComplete, "percentComplete");
  if (values.finishes === undefined)
    return { timing: held(share, timing.durationMs, isAnimator ? undefined : timing.easing) };
  const reversed = values.finishes === false;
  const seconds =
    timing.durationMs / 1000 / numberOf(platform, values.completionSpeed, "completionSpeed");
  const chosen = isAnimator ? values.timingCurve : values.completionCurve;
  const next =
    chosen !== undefined
      ? timingFrom(platform, chosen, timingOf)
      : isAnimator
        ? timing.easing
        : { kind: "spring", mass: 1, stiffness: 1, damping: 2 };
  return {
    timing: goesOn(next, {
      shown: isAnimator ? share : valueOf(timing.easing, share),
      whole: seconds,
      left: (reversed ? share : play.flip(share)) * seconds,
      reversed,
    }),
  };
}

/** What the application animates beside a transition of the screen takes its timing: that of the
 * animation the application gives the transition, or of UIKit's own for the name of one. */
export function besideTiming({ platform, rule, values }: Data, timingOf: any) {
  const transition = values[rule.of] ?? gap("The animation of the transition is not known");
  const spec = isNode(transition)
    ? transition
    : (rule.timings[transition] ?? ruleOf(platform, "transitions", transition)?.defaults?.$spec);
  return {
    timing: timingOf(
      platform,
      spec ?? gap("The animation of the transition is not known", transition),
    ).timing,
  };
}
