// Keyframe tracks of SwiftUI, whose keyframes depend on their neighbours: a cubic keyframe takes
// its speed from both sides, and a spring goes on at the speed it finds. The rules were read
// from `KeyframeTimeline` (scripts/platforms/uikit-motion-host). Times here are in seconds.
import { cubicSegment } from "./motion-splines.mjs";
import { creeps, restingAfter, springAt } from "./motion-springs.mjs";
import { curveOf } from "./motion-curves.mjs";
import { gap, own } from "./motion-table.mjs";

/** The end speed of `UnitCurve.easeIn` as SwiftUI gives it. The control point lies on the end
 * there, and other such curves give no usable speed. */
const EASE_IN = [0.42, 0, 1, 1];

/** How fast a curve leaves its start and reaches its end, as `UnitCurve.velocity(at:)` says. */
function edgeSpeeds(easing) {
  if (!easing) return [1, 1];
  if (easing.kind !== "cubicBezier") return gap("keyframeSpeed");
  const [x1, y1, x2, y2] = easing.points;
  const start = x1 || y1 ? y1 / x1 : 1;
  const end = EASE_IN.every((value, index) => value === easing.points[index]) ? 0 : (1 - y2) / (1 - x2);
  return [start, end];
}

const steady = (speed) => (Number.isFinite(speed) ? speed : gap("keyframeSpeed"));

/** The speed at which a cubic keyframe arrives, from what comes after it. */
function arrival(step, next, from) {
  if (step.endSpeed !== undefined) return step.endSpeed;
  if (!next || next.kind === "move") return 0;
  if (next.startSpeed !== undefined) return next.startSpeed;
  if (next.kind === "linear") return ((next.to - step.to) / next.seconds) * edgeSpeeds(next.easing)[0];
  // A spring counts as long as the keyframe before it, whatever its own length.
  return (next.to - from) / (step.seconds + (next.kind === "spring" ? step.seconds : next.seconds));
}

/** The speed at which a cubic keyframe starts. After another cubic it is that between the
 * two, even if the one before was told to arrive at another. It counts from the `goal` before
 * them, which a spring that was cut short did not reach. */
function departure(step, last, from) {
  if (step.startSpeed !== undefined) return step.startSpeed;
  return last.kind === "cubic" ? (step.to - last.goal) / (last.seconds + step.seconds) : last.speed(from);
}

const KINDS = {
  move: ({ from }) => ({ frames: [{ at: 0, value: from }], seconds: 0, speed: () => 0 }),
  linear({ step, from }) {
    const { to, seconds, easing } = step;
    return { frames: [{ at: 0, value: from, ...(easing ? { easing } : {}) }], seconds, speed: () => ((to - from) / seconds) * edgeSpeeds(easing)[1] };
  },
  cubic({ step, next, last, from }) {
    const { to, seconds } = step;
    const speeds = [departure(step, last, from), arrival(step, next, from)].map(steady);
    const segment = cubicSegment({ offset: 0, value: from }, { offset: 1, value: to }, speeds.map((speed) => speed * seconds));
    return { frames: segment.map(({ offset, ...frame }) => ({ at: offset * seconds, ...frame })), seconds, speed: () => speeds[1] };
  },
  spring({ step, last, from }) {
    const { to, spring } = step;
    const way = to - from;
    const speed = steady(step.startSpeed ?? last.speed(from));
    const seconds = step.seconds ?? restingAfter(spring, way, speed);
    if (!way && speed) gap("A spring that leaves its goal and comes back has no form in the model");
    const { stepMs: _exact, ...constants } = spring;
    const easing = { ...constants, ...(speed ? { velocity: speed / way } : {}) };
    const end = springAt(spring, -way, speed, seconds);
    const frames = way ? [{ at: 0, value: from, easing }, { at: seconds, value: to }] : [{ at: 0, value: from }];
    // `Spring.velocity` counts the way as a speed where the spring creeps, and the next keyframe
    // starts from its answer.
    return { frames, seconds, end: to + end.place, speed: () => end.speed + (creeps(spring) ? way : 0) };
  },
};

/** A keyframe of the source as a step: its `kind`, its value `to`, its length in `seconds` and
 * what the source says of its speeds. */
function stepOf(platform, rule, { type, arguments: given = {} }, { milliseconds, timingOf }) {
  const known = own(rule.steps, type) ?? gap("The keyframe kind is not known", type);
  const { kind } = known;
  const length = given[rule.duration];
  if (length === undefined && !["move", "spring"].includes(kind)) gap("noDuration");
  const seconds = length === undefined ? undefined : milliseconds(platform, length, rule.unit, rule.duration) / 1000;
  const step = { kind, seconds, to: given[rule.value], startSpeed: given[rule.startSpeed], endSpeed: given[rule.endSpeed] };
  if (kind === "spring") return { ...step, spring: timingOf(platform, given[rule.spring] ?? { type: known.spring }).timing.easing };
  if (kind !== "linear") return step;
  const easing = curveOf(platform, given[rule.easing] ?? known.curve);
  return { ...step, easing: easing.kind === "linear" ? undefined : easing };
}

/** The keyframes of a track from its first value. `readers` read the lengths and springs. */
export function trackFrames(platform, rule, list, initial, readers) {
  const steps = list.map((step) => stepOf(platform, rule, step, readers));
  if (![initial, ...steps.map(({ to }) => to)].every(Number.isFinite)) gap("trackValues");
  let [time, from, last] = [0, initial, { speed: () => 0 }];
  const frames = [];
  steps.forEach((step, index) => {
    if (step.kind !== "move" && step.seconds === 0) gap("noDuration");
    const run = KINDS[step.kind]({ step, next: steps[index + 1], last, from });
    frames.push(...run.frames.map(({ at, ...frame }) => ({ at: time + at, ...frame })));
    const goal = index ? steps[index - 1].to : initial;
    last = { kind: step.kind, goal, seconds: run.seconds, speed: run.speed };
    time += run.seconds;
    from = run.end ?? step.to;
  });
  frames.push({ at: time, value: from });
  if (!time) gap("noDuration");
  return { timing: { durationMs: time * 1000 }, frames: frames.map(({ at, ...frame }) => ({ offset: Math.min(at / time, 1), ...frame })) };
}
