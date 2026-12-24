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

/** Where a spring is after `seconds`, from its goal, and how fast it moves there. It starts
 * `place` away from the goal with `speed`. */
export function springAt({ mass, stiffness, damping }, place, speed, seconds) {
  const slowed = damping / (2 * mass);
  const square = slowed ** 2 - stiffness / mass;
  const fades = Math.exp(-slowed * seconds);
  const pull = speed + slowed * place;
  const turn = Math.sqrt(Math.abs(square));
  const isCritical = turn < 1e-6 * slowed;
  const [cos, sin] = square < 0 ? [Math.cos(turn * seconds), Math.sin(turn * seconds) / turn] : [Math.cosh(turn * seconds), Math.sinh(turn * seconds) / turn];
  const [even, odd] = isCritical ? [1, seconds] : [cos, sin];
  const slope = isCritical ? 0 : square * odd;
  return { place: fades * (place * even + pull * odd), speed: fades * (place * slope + pull * even) - slowed * fades * (place * even + pull * odd) };
}

/** Whether a spring creeps to its goal, slower than it could. */
export const creeps = ({ mass, stiffness, damping }) => damping > 2 * Math.sqrt(stiffness * mass) * (1 + 1e-9);

/** What is left of the way when SwiftUI ends a spring keyframe, and the steps in which it
 * looks for that moment where the spring does not swing (measured). */
const LEFT = 1e-4;
const LOOKS = 0.1;

/** How long a spring keyframe without a length of its own takes, in seconds. */
export function restingAfter(spring, way, speed) {
  const { mass, stiffness, damping } = spring;
  const slowed = damping / (2 * mass);
  if (!(slowed > 0)) gap("A spring without damping never comes to rest");
  if (slowed < Math.sqrt(stiffness / mass) * (1 - 1e-9)) return Math.log((Math.abs(way) + Math.abs(speed - slowed * way)) / LEFT) / slowed;
  let seconds = 0;
  while (Math.abs(springAt(spring, -way, speed, seconds).place) >= LEFT) seconds += LOOKS;
  return seconds;
}

/** The steps in which the end of a Compose spring is looked for. */
const LOOK_SECONDS = 1e-4;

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
export function restSeconds(spring, share, threshold) {
  const near = threshold / Math.abs(share.distance);
  if (!(spring.damping > 0)) gap("A spring without damping never comes to rest");
  let seconds = 0;
  while (reach(spring, share.speed, seconds) >= near) seconds += LOOK_SECONDS;
  return seconds;
}
