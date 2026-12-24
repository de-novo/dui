// Movement that friction slows down: `{ timing, distance }`, where the speed at the start
// decides the distance, and for a fling the time as well (source model §9).
import { gap, numberOf } from "./motion-table.mjs";

/** A speed that falls in proportion to itself. The table gives the rate per second, or the
 * source a drag: the share of the speed that is left after one of `perSecond` steps. */
export function decayOf({ platform, rule, values }) {
  const number = (field) => numberOf(platform, values[rule[field]] ?? rule[field], rule[field]);
  if (rule.steady && values[rule.steady]) gap("A steady loss of speed besides the friction has no form in the model");
  const rate = rule.drag ? -Math.log(number("drag")) * (rule.perSecond ?? 1) : rule.rate * (rule.multiplier ? number("multiplier") : 1);
  if (!(rate > 0)) gap("A friction that does not slow the movement has no end");
  const speed = values[rule.velocity];
  const timing = { easing: { kind: "decay", rate } };
  return speed === undefined ? { timing } : { timing, distance: numberOf(platform, speed, rule.velocity) / rate };
}

// Android's scroller, in density-independent pixels: the pull of gravity for 160 of them to
// an inch, tuned by 0.84, and the exponent with which the speed falls.
const PULL = 9.80665 * 39.37 * 160 * 0.84;
const EXPONENT = Math.log(0.78) / Math.log(0.9);
const INFLEXION = 0.35;

/** A fling: a faster start goes further and longer. `stretch` is the length of the curve as
 * a share of Android's, and `wholeMs` cuts it to whole milliseconds, as Compose does. */
export function flingOf({ platform, rule, values }, curve) {
  if (values[rule.velocity] === undefined) gap("flingSpeed");
  const speed = numberOf(platform, values[rule.velocity], rule.velocity);
  const drag = numberOf(platform, values[rule.friction], rule.friction) * PULL;
  if (!speed) return { timing: { durationMs: 0 }, distance: 0 };
  const strength = Math.log((INFLEXION * Math.abs(speed)) / drag) / (EXPONENT - 1);
  const durationMs = 1000 * Math.exp(strength) * (rule.stretch ?? 1);
  return {
    timing: { durationMs: rule.wholeMs ? Math.floor(durationMs) : durationMs, easing: curve },
    distance: Math.sign(speed) * drag * Math.exp(EXPONENT * strength),
  };
}
