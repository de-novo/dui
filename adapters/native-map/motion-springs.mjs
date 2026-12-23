// Springs of the platforms as the mass, stiffness and damping of the model's `spring` easing.
import { gap, numberOf } from "./motion-table.mjs";

// The swing that springs of UIKit and SwiftUI have left at the end of their duration
// (measured; SwiftUI also documents it as the default of `epsilon`).
const REST = 0.001;

/** The angular frequency at which a spring with this damping ratio, released at rest or
 * moving away from its goal, has `rest` of its swing left after `seconds`. */
export function dampedFrequency(seconds, ratio, speed = 0, rest = REST) {
  const root = Math.sqrt(Math.max(1 - ratio * ratio, 0));
  const swing = (w) =>
    ratio < 1
      ? ((ratio * w - speed) / (w * root)) * Math.exp(-ratio * w * seconds)
      : (1 + (w - speed) * seconds) * Math.exp(-w * seconds);
  let [low, high] = [0, 1];
  while (swing(high) > rest) [low, high] = [high, high * 2];
  for (let step = 0; step < 80; step++) {
    const middle = (low + high) / 2;
    if (swing(middle) > rest) low = middle;
    else high = middle;
  }
  return high;
}

// A positive bounce is what the damping lacks to its critical amount. A negative one damps
// more, and −1 would never arrive.
function ratioOf(bounce) {
  if (bounce < 0) return 1 / (1 + bounce);
  return 1 - bounce;
}

const fromFrequency = (frequency, ratio, mass = 1) => ({
  mass,
  stiffness: mass * frequency * frequency,
  damping: 2 * mass * ratio * frequency,
});

/** The spring that comes to rest after `seconds`. */
export function settlingSpring(seconds, ratio, { speed = 0, rest, critical } = {}) {
  if (speed > 0) gap("pastSpeed");
  if (!(ratio > 0) || (ratio > 1 && !critical)) gap("dampedDuration");
  const damped = Math.min(ratio, 1);
  return fromFrequency(dampedFrequency(seconds, damped, speed, rest), damped);
}

/** The three constants from whichever form the source uses. `seconds` is one unit of time. */
function constants(rule, number, seconds) {
  const has = (field) => rule[field] !== undefined && number(rule[field]) !== undefined;
  const get = (field) => (rule[field] === undefined ? undefined : number(rule[field]));
  if (has("dampedDuration"))
    return settlingSpring(get("dampedDuration") * seconds, get("ratio"), { speed: get("velocity"), rest: get("rest"), critical: rule.critical });
  if (has("stiffness")) {
    const mass = has("mass") ? get("mass") : 1;
    // Core Animation damps no more than to the critical amount, unless told to.
    const most = rule.capped ? 2 * Math.sqrt(get("stiffness") * mass) : Infinity;
    if (has("damping")) return { mass, stiffness: get("stiffness"), damping: Math.min(get("damping"), most) };
    return fromFrequency(Math.sqrt(get("stiffness") / mass), get("ratio"), mass);
  }
  if (has("response")) return fromFrequency((2 * Math.PI) / (get("response") * seconds), get("ratio"));
  if (!has("duration")) gap("noDuration");
  const bounce = (has("bounce") ? get("bounce") : 0) + (rule.baseBounce ?? 0);
  if (bounce <= -1) gap("A bounce of −1 never arrives");
  return fromFrequency((2 * Math.PI) / (get("duration") * seconds), ratioOf(bounce));
}

/** The easing of a spring from its rule and the arguments of the call. */
export function springOf(platform, rule, values, seconds) {
  const number = (name) => (values[name] === undefined ? undefined : numberOf(platform, values[name], name));
  const velocity = rule.velocity ? number(rule.velocity) : undefined;
  const spring = constants({ ...rule, capped: rule.capped && values[rule.capped] !== true }, number, seconds);
  if (!(spring.stiffness > 0) || !Number.isFinite(spring.stiffness)) gap("The spring has no stiffness or no duration");
  return { kind: "spring", ...spring, ...(velocity ? { velocity } : {}), ...rule.fixed };
}
