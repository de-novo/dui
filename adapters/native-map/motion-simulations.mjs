// Movement that a simulation computes step by step, where its forces change on the way or a
// bound stops it: the places at its times as keyframes (source model §9).
import { argumentsOf, gap, isNode, numberOf, ruleOf } from "./motion-table.mjs";
import { timingOf } from "./motion-timing.mjs";

// Fast enough that the way between two steps is straight for the fastest springs.
const STEP_MS = 1000 / 480;
const LONGEST_MS = 20000;
/** Pixels that no one sees. */
const REST = 0.05;

/** A spring that starts `away` from its goal with a speed, as its distance over time. */
export function springFrom({ mass = 1, stiffness, damping }, away, speed) {
  const slowing = damping / (2 * mass);
  const square = slowing * slowing - stiffness / mass;
  if (Math.abs(square) < 1e-9) return (t) => (away + (speed + slowing * away) * t) * Math.exp(-slowing * t);
  const root = Math.sqrt(Math.abs(square));
  const side = (speed + slowing * away) / root;
  if (square < 0) return (t) => (away * Math.cos(root * t) + side * Math.sin(root * t)) * Math.exp(-slowing * t);
  return (t) => ((away + side) * Math.exp((root - slowing) * t) + (away - side) * Math.exp((-root - slowing) * t)) / 2;
}

/** A movement is `at(seconds)`, and `end`, where it comes to rest. */
const MOVEMENTS = {
  friction({ number }) {
    const [start, speed, rate] = [number("position"), number("velocity"), -Math.log(number("drag"))];
    if (!(rate > 0)) gap("A friction that does not slow the movement has no end");
    return { at: (t) => start + (speed / rate) * (1 - Math.exp(-rate * t)), end: start + speed / rate };
  },
  spring({ number, spring }) {
    const [start, end] = [number("start"), number("end")];
    const distance = springFrom(spring("spring"), start - end, number("velocity"));
    return { at: (t) => end + distance(t), end };
  },
  // Friction inside the bounds. Past one, or once it gets there, a spring takes over with the
  // speed the movement has.
  bouncing({ number, spring }) {
    const [start, speed, low, high] = ["position", "velocity", "leadingExtent", "trailingExtent"].map(number);
    const edge = start < low ? low : start > high ? high : undefined;
    const back = (from, bound, startSpeed) => {
      const distance = springFrom(spring("spring"), from - bound, startSpeed);
      return { at: (t) => bound + distance(t), end: bound };
    };
    if (edge !== undefined) return back(start, edge, speed);
    const rate = -Math.log(number("drag"));
    const rest = start + speed / rate;
    const bound = rest < low ? low : rest > high ? high : undefined;
    const slowed = (t) => start + (speed / rate) * (1 - Math.exp(-rate * t));
    if (bound === undefined) return { at: slowed, end: rest };
    const time = -Math.log(1 - ((bound - start) * rate) / speed) / rate;
    const after = back(bound, bound, speed * Math.exp(-rate * time));
    return { at: (t) => (t < time ? slowed(t) : after.at(t - time)), end: bound };
  },
  clamped({ number, movement }) {
    const [inner, low, high] = [movement("simulation"), number("xMin"), number("xMax")];
    const within = (x) => Math.min(Math.max(x, low), high);
    return { at: (t) => within(inner.at(t)), end: within(inner.end) };
  },
};

/** The movement that a call of the source computes. */
export function movementOf(platform, call) {
  const name = isNode(call) ? call.type : undefined;
  const rule = (name && ruleOf(platform, "simulations", name)) || gap("The simulation is not known", name);
  const values = argumentsOf(rule, call.arguments);
  if (values.constantDeceleration) gap("A steady loss of speed besides the friction has no form in the model");
  return MOVEMENTS[rule.movement]({
    number: (field) => (values[field] === "-infinite" ? -Infinity : numberOf(platform, values[field], field)),
    spring: (field) => timingOf(platform, values[field]).timing.easing,
    movement: (field) => movementOf(platform, values[field]),
  });
}

/** The places that a straight line between the kept ones misses by more than `rest`. */
function thinned(places, rest) {
  const [first, last] = [places[0], places.at(-1)];
  const line = ({ time }) => first.value + ((last.value - first.value) * (time - first.time)) / (last.time - first.time);
  let [far, at] = [rest, 0];
  places.forEach((place, index) => {
    const off = Math.abs(place.value - line(place));
    if (index && index < places.length - 1 && off > far) [far, at] = [off, index];
  });
  return at ? [...thinned(places.slice(0, at + 1), rest).slice(0, -1), ...thinned(places.slice(at), rest)] : [first, last];
}

/** Whether the table knows this call as a simulation. */
export const isSimulation = (platform, call) => isNode(call) && !!ruleOf(platform, "simulations", call.type);

/** The keyframes of a movement until it rests: `{ timing, frames }`. `rest` is how near its end
 * it is at rest, and how far a straight line between two keyframes may run from it. */
export function sampled({ at, end }, rest = REST) {
  const places = [];
  let moving = 0;
  for (let step = 0; step * STEP_MS <= LONGEST_MS; step++) {
    const value = at((step * STEP_MS) / 1000);
    places.push({ time: step * STEP_MS, value });
    if (Math.abs(value - end) > rest) moving = step + 1;
  }
  if (moving * STEP_MS > LONGEST_MS || !Number.isFinite(end)) gap("The movement of the simulation does not come to rest");
  if (!moving) return { timing: { durationMs: 0 }, frames: [{ offset: 0, value: end }, { offset: 1, value: end }] };
  const kept = thinned([...places.slice(0, moving), { time: moving * STEP_MS, value: end }], rest);
  const durationMs = moving * STEP_MS;
  return { timing: { durationMs }, frames: kept.map(({ time, value }) => ({ offset: time / durationMs, value })) };
}

/** The keyframes of a call of the source that is a simulation. */
export const simulated = (platform, call) => sampled(movementOf(platform, call));
