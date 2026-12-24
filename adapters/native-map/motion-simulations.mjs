// Movement that a simulation computes step by step, where its forces change on the way or a
// bound stops it: the places at its times as keyframes (source model §9).
import { argumentsOf, gap, isNode, isRecord, numberOf, ruleOf } from "./motion-table.mjs";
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

/** The first time in `[low, high]` where `passed(t)` holds, which it does from then on. */
function firstTime(passed, low, high) {
  for (let step = 0; step < 100; step++) {
    const middle = (low + high) / 2;
    if (passed(middle)) high = middle;
    else low = middle;
  }
  return high;
}

/** A speed that friction slows by `drag` each second and a steady `deceleration` slows too,
 * until it stops (friction_simulation.dart): `{ at, speedAt, stop }`. */
function slowing(start, speed, drag, deceleration = 0) {
  const rate = -Math.log(drag);
  if (!(rate > 0)) gap("A friction that does not slow the movement has no end");
  const steady = Math.sign(speed) * deceleration;
  const speedAt = (t) => speed * Math.exp(-rate * t) - steady * t;
  const place = (t) => start + (speed / rate) * (1 - Math.exp(-rate * t)) - (steady * t * t) / 2;
  if (!deceleration) return { at: place, speedAt, stop: Infinity, end: start + speed / rate };
  const stop = firstTime((t) => Math.sign(speedAt(t)) !== Math.sign(speed), 0, Math.abs(speed / deceleration));
  return { at: (t) => place(Math.min(t, stop)), speedAt: (t) => (t < stop ? speedAt(t) : 0), stop, end: place(stop) };
}

/** The steps in which Flutter's test of being done is looked for without frames of the screen. */
const DONE_SECONDS = 1e-4;

/** The times, from the start of the movement, at which the test of being done is made: each frame
 * of the screen when the tolerance has its `frame` (an animation controller tests at each tick, and
 * the movement may have begun `startsAt` into the frames), otherwise fine steps. */
function testTimes(tolerance, startsAt) {
  if (tolerance.frame === undefined) return (index) => index * DONE_SECONDS;
  const perSecond = 1 / tolerance.frame;
  const first = Math.ceil(startsAt * perSecond - 1e-9);
  return (index) => (first + index) / perSecond - startsAt;
}

/** A movement that its simulation calls done once its speed, and with `near` its distance from the
 * end, are within the `tolerance` of the source. Then the content stays where it is, or with
 * `snaps` goes to the end at once (ScrollSpringSimulation). */
function settles({ at, end }, tolerance, { snaps = false, near = false, startsAt = 0 } = {}) {
  if (!tolerance) return { at, end };
  const speed = (t) => (at(t + 1e-6) - at(Math.max(t - 1e-6, 0))) / (t > 1e-6 ? 2e-6 : 1e-6);
  const isDone = (t) => Math.abs(speed(t)) < tolerance.velocity && (!near || Math.abs(at(t) - end) < tolerance.distance);
  const timeOf = testTimes(tolerance, startsAt);
  let index = 0;
  while (!isDone(timeOf(index))) {
    index += 1;
    if (timeOf(index) * 1000 > LONGEST_MS) gap("The movement of the simulation does not come to rest");
  }
  const done = timeOf(index);
  const stop = snaps ? end : at(done);
  return { at: (t) => (t < done ? at(t) : stop), end: stop, done, before: at };
}

/** The tolerance a source gives a simulation, and the `frame` in seconds at which it is tested. */
function toleranceIn(platform, tolerance) {
  const [distance, velocity] = [numberOf(platform, tolerance.distance, "distance"), numberOf(platform, tolerance.velocity, "velocity")];
  return { distance, velocity, ...(tolerance.frame === undefined ? {} : { frame: numberOf(platform, tolerance.frame, "frame") }) };
}

/** A movement is `at(seconds)`, and `end`, where it comes to rest. */
const MOVEMENTS = {
  friction({ number, tolerance }) {
    const { at, end } = slowing(number("position"), number("velocity"), number("drag"), number("constantDeceleration"));
    return settles({ at, end }, tolerance);
  },
  spring({ number, spring, tolerance }) {
    const [start, end] = [number("start"), number("end")];
    const distance = springFrom(spring("spring"), start - end, number("velocity"));
    return settles({ at: (t) => end + distance(t), end }, tolerance, { snaps: true, near: true });
  },
  // Friction inside the bounds. Past one, or once it gets there, a spring takes over with the
  // speed the movement has.
  bouncing({ number, spring, tolerance }) {
    const [start, speed, low, high] = ["position", "velocity", "leadingExtent", "trailingExtent"].map(number);
    const edge = start < low ? low : start > high ? high : undefined;
    const back = (from, bound, startSpeed, startsAt = 0) => {
      const distance = springFrom(spring("spring"), from - bound, startSpeed);
      return settles({ at: (t) => bound + distance(t), end: bound }, tolerance, { snaps: true, near: true, startsAt });
    };
    if (edge !== undefined) return back(start, edge, speed);
    const slowed = slowing(start, speed, number("drag"), number("constantDeceleration"));
    const bound = slowed.end < low ? low : slowed.end > high ? high : undefined;
    if (bound === undefined) return settles({ at: slowed.at, end: slowed.end }, tolerance);
    const past = (t) => (speed > 0 ? slowed.at(t) >= bound : slowed.at(t) <= bound);
    const time = firstTime(past, 0, Number.isFinite(slowed.stop) ? slowed.stop : 60);
    const after = back(bound, bound, slowed.speedAt(time), time);
    const done = after.done === undefined ? undefined : time + after.done;
    const before = after.before && ((t) => (t < time ? slowed.at(t) : after.before(t - time)));
    return { at: (t) => (t < time ? slowed.at(t) : after.at(t - time)), end: bound, ...(done === undefined ? {} : { done, before }) };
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
  return MOVEMENTS[rule.movement]({
    number: (field) => (values[field] === "-infinite" ? -Infinity : numberOf(platform, values[field], field)),
    spring: (field) => timingOf(platform, values[field]).timing.easing,
    movement: (field) => movementOf(platform, values[field]),
    tolerance: isRecord(values.tolerance) ? toleranceIn(platform, values.tolerance) : undefined,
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
export function sampled(movement, rest = REST) {
  if (movement.done !== undefined) return sampledUntilDone(movement, rest);
  const { at, end } = movement;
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

/** The keyframes of a movement that its simulation ends at `done`: there the content goes from
 * where the way has come to its `end` at once, by two keyframes at the same time. */
function sampledUntilDone({ before, end, done }, rest) {
  const durationMs = done * 1000;
  if (durationMs === 0) return { timing: { durationMs: 0 }, frames: [{ offset: 0, value: end }, { offset: 1, value: end }] };
  const places = [];
  for (let step = 0; step * STEP_MS < durationMs; step++) places.push({ time: step * STEP_MS, value: before((step * STEP_MS) / 1000) });
  const kept = thinned([...places, { time: durationMs, value: before(done) }], rest);
  const frames = kept.map(({ time, value }) => ({ offset: time / durationMs, value }));
  return { timing: { durationMs }, frames: Math.abs(before(done) - end) > 1e-9 ? [...frames, { offset: 1, value: end }] : frames };
}

/** The keyframes of a call of the source that is a simulation. */
export const simulated = (platform, call) => sampled(movementOf(platform, call));
