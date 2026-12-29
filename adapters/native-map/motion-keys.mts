type Data = Record<string, any>;
import { clock } from "./rust.mts";
// Keyframe tracks of SwiftUI, whose keyframes depend on their neighbours: a cubic keyframe takes
// its speed from both sides, and a spring goes on at the speed it finds. The rules were read
// from `KeyframeTimeline` (scripts/platforms/uikit-motion-host). Times here are in seconds.
import { cubicSegment } from "./motion-outlines.mts";
import { creeps, restingAfter, springAt, curveOf } from "./motion-solvers.mts";
import { gap, own } from "./motion-table.mts";

function edgeSpeed(easing: any, end: any) {
  if (!easing) return 1;
  if (easing.kind !== "cubicBezier") return gap("keyframeSpeed");
  const [a, b, c, d] = easing.points;
  return clock.edge_speed(a, b, c, d, end);
}
const steady = (speed: number) => (Number.isFinite(speed) ? speed : gap("keyframeSpeed"));

/** The speed at which a cubic keyframe arrives, from what comes after it. */
function arrival(step: Data, next: Data, from: any) {
  if (step.endSpeed !== undefined) return step.endSpeed;
  if (!next || next.kind === "move") return 0;
  if (next.startSpeed !== undefined) return next.startSpeed;
  if (next.kind === "linear")
    return ((next.to - step.to) / next.seconds) * edgeSpeed(next.easing, false);
  // A spring counts as long as the keyframe before it, whatever its own length.
  return clock.joint_speed(
    from,
    next.to,
    step.seconds,
    next.kind === "spring" ? step.seconds : next.seconds,
  );
}

/** The speed at which a cubic keyframe starts. After another cubic it is that between the
 * two, even if the one before was told to arrive at another. It counts from the `goal` before
 * them, which a spring that was cut short did not reach. */
function departure(step: Data, last: Data, from: any) {
  if (step.startSpeed !== undefined) return step.startSpeed;
  return last.kind === "cubic"
    ? clock.joint_speed(last.goal, step.to, last.seconds, step.seconds)
    : last.speed(from);
}

const KINDS: Data = {
  move: ({ from }: Data) => ({ frames: [{ at: 0, value: from }], seconds: 0, speed: () => 0 }),
  linear({ step, from }: Data) {
    const { to, seconds, easing } = step;
    return {
      frames: [{ at: 0, value: from, ...(easing ? { easing } : {}) }],
      seconds,
      speed: () => ((to - from) / seconds) * edgeSpeed(easing, true),
    };
  },
  cubic({ step, next, last, from }: Data) {
    const { to, seconds } = step;
    const speeds = [departure(step, last, from), arrival(step, next, from)].map(steady);
    const segment = cubicSegment(
      { offset: 0, value: from },
      { offset: 1, value: to },
      speeds.map((speed: number) => speed * seconds),
    );
    return {
      frames: segment.map(({ offset, ...frame }: Data) => ({ at: offset * seconds, ...frame })),
      seconds,
      speed: () => speeds[1],
    };
  },
  spring({ step, last, from }: Data) {
    const { to, spring } = step;
    const way = to - from;
    const speed = steady(step.startSpeed ?? last.speed(from));
    const seconds = step.seconds ?? restingAfter(spring, way, speed);
    if (!way && speed) gap("A spring that leaves its goal and comes back has no form in the model");
    const { stepMs: _exact, ...constants } = spring;
    const easing = { ...constants, ...(speed ? { velocity: speed / way } : {}) };
    const end = springAt(spring, -way, speed, seconds);
    const frames = way
      ? [
          { at: 0, value: from, easing },
          { at: seconds, value: to },
        ]
      : [{ at: 0, value: from }];
    // `Spring.velocity` counts the way as a speed where the spring creeps, and the next keyframe
    // starts from its answer.
    return {
      frames,
      seconds,
      end: to + end.place,
      speed: () => end.speed + (creeps(spring) ? way : 0),
    };
  },
};

/** A keyframe of the source as a step: its `kind`, its value `to`, its length in `seconds` and
 * what the source says of its speeds. */
function stepOf(
  platform: string,
  rule: Data,
  { type, arguments: given = {} }: Data,
  { milliseconds, timingOf }: Data,
) {
  const known = own(rule.steps, type) ?? gap("The keyframe kind is not known", type);
  const { kind } = known;
  const length = given[rule.duration];
  if (length === undefined && !["move", "spring"].includes(kind)) gap("noDuration");
  const seconds =
    length === undefined
      ? undefined
      : milliseconds(platform, length, rule.unit, rule.duration) / 1000;
  const step = {
    kind,
    seconds,
    to: given[rule.value],
    startSpeed: given[rule.startSpeed],
    endSpeed: given[rule.endSpeed],
  };
  if (kind === "spring")
    return {
      ...step,
      spring: timingOf(platform, given[rule.spring] ?? { type: known.spring }).timing.easing,
    };
  if (kind !== "linear") return step;
  const easing = curveOf(platform, given[rule.easing] ?? known.curve);
  return { ...step, easing: easing.kind === "linear" ? undefined : easing };
}

/** The keyframes of a track from its first value. `readers` read the lengths and springs. */
export function trackFrames(platform: string, rule: Data, list: any, initial: any, readers: Data) {
  const steps = list.map((step: Data) => stepOf(platform, rule, step, readers));
  if (![initial, ...steps.map(({ to }: Data) => to)].every(Number.isFinite)) gap("trackValues");
  let [time, from, last]: [number, number, Data] = [0, initial, { speed: () => 0 }];
  const frames = [];
  steps.forEach((step: Data, index: number) => {
    if (step.kind !== "move" && step.seconds === 0) gap("noDuration");
    const run = KINDS[step.kind]({ step, next: steps[index + 1], last, from });
    frames.push(...run.frames.map(({ at, ...frame }: Data) => ({ at: time + at, ...frame })));
    const goal = index ? steps[index - 1].to : initial;
    last = { kind: step.kind, goal, seconds: run.seconds, speed: run.speed };
    time += run.seconds;
    from = run.end ?? step.to;
  });
  frames.push({ at: time, value: from });
  if (!time) gap("noDuration");
  return {
    timing: { durationMs: time * 1000 },
    frames: frames.map(({ at, ...frame }: Data) => ({ offset: Math.min(at / time, 1), ...frame })),
  };
}
