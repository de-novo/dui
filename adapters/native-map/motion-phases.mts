type Data = Record<string, any>;
import { physics } from "./rust.mts";
// A view of SwiftUI that goes through phases (source model §9). The animation of a phase takes the
// value there, and the next phase begins when its duration is over, whether a spring has come to
// rest by then or not. Measured with scripts/platforms/motion-host-shared/Phases.swift.
import { valueOf } from "./motion-running.mts";
import { springAt } from "./motion-solvers.mts";
import { gap, listOf, ruleOf } from "./motion-table.mts";
import { thinned } from "./motion-outlines.mts";

/** The steps in seconds in which SwiftUI moves a spring, and in which the way is looked at here. */
const STEP = 1 / 300;
/** The part of the way that no one sees. */
const SEEN = 0.0005;
/** The most rounds until springs begin each one alike, and the most seconds until the last rests. */
const ROUNDS = 20;
const LONGEST = 10;

/** A spring that has moved for `seconds`, in SwiftUI's own steps where it takes them. */
function sprung(spring: any, place: any, speed: number, seconds: number) {
  if (!spring.stepMs) return springAt(spring, place, speed, seconds);
  [place, speed] =
    physics.phase_step(
      place,
      speed,
      seconds,
      spring.stepMs,
      spring.stiffness,
      spring.damping,
      spring.mass,
    ) ?? gap("The phase clock cannot advance");
  return { place, speed };
}

/** How long a phase lasts in milliseconds: a spring has its duration, one undamped swing, for
 * which SwiftUI leaves out the mass of a spring that is given by its constants. */
function lengthOf(
  platform: string,
  spec: any,
  { delayMs = 0, durationMs, easing, iterations = 1 }: Data,
) {
  if (easing?.kind !== "spring")
    return iterations === "infinite"
      ? gap("A phase whose animation repeats without end has no next one")
      : physics.phase_length(delayMs, durationMs, iterations, 0, 0, 0);
  if (iterations !== 1) gap("springLength");
  const mass = ruleOf(platform, "timings", spec.type)?.phaseWithoutMass ? 1 : easing.mass;
  return physics.phase_length(delayMs, 0, 1, 1, mass, easing.stiffness);
}

/** The steps from phase to phase: `to`, when it begins and how long it lasts in milliseconds. */
function stepsOf({ platform, phases, animations, once }: Data, timingOf: any) {
  const steps = [];
  let begin = 0;
  for (let index = 1; index <= phases.length; index++) {
    const spec = animations[index % phases.length];
    const timing = spec ? timingOf(platform, spec).timing : undefined;
    const length = timing ? lengthOf(platform, spec, timing) : 0;
    steps.push({ to: phases[index % phases.length], begin, length, timing });
    begin += length;
  }
  if (!begin && !once) gap("Phases that follow each other at once have no end");
  return { steps, length: begin };
}

/** Keyframes of a way whose curves each end with their phase. */
function framesOf(first: any, steps: any, length: any) {
  const frames = [{ offset: 0, value: first }];
  for (const { to, begin, length: own, timing } of steps) {
    const { delayMs = 0, easing } = timing ?? {};
    if (delayMs)
      frames.push({ offset: (begin + delayMs) / length, value: frames[frames.length - 1].value });
    if (easing) Object.assign(frames[frames.length - 1], { easing });
    frames.push({ offset: (begin + own) / length, value: to });
  }
  return frames;
}

/** The movement that goes on from `under` to a phase at the second `begin`. A curve leads from the
 * movement under it to the phase, and a spring takes over its place and speed. */
function movement(under: any, { to, begin, timing }: Data) {
  if (!timing) return { at: () => to };
  const { delayMs = 0, durationMs, easing } = timing;
  const start = begin + delayMs / 1000;
  if (easing?.kind !== "spring") {
    const at = (time: any) => {
      const share = ((time - start) * 1000) / durationMs;
      const from = under.at(time);
      return share >= 1 ? to : share <= 0 ? from : from + (to - from) * valueOf(easing, share);
    };
    return { at };
  }
  const { place, speed } = under.stateAt?.(start) ?? { place: under.at(start), speed: 0 };
  const stateAt = (time: any) => {
    const moved = sprung(easing, place - to, speed, time - start);
    return { place: to + moved.place, speed: moved.speed };
  };
  return { stateAt, at: (time: any) => (time < start ? under.at(time) : stateAt(time).place) };
}

/** The numbers of each round, a row for each step of time, until two rounds are alike. */
function roundsOf(first: any, { steps, length }: Data, near: any) {
  const seconds = length / 1000;
  const count = Math.max(Math.ceil(seconds / STEP), 1);
  const rounds: number[][] = [];
  let now: Data = { at: () => first };
  for (let round = 0; round < ROUNDS; round++) {
    const rows = [];
    let next = 0;
    for (let row = 0; row <= count; row++) {
      const time = (round + row / count) * seconds;
      // The last row of a round is the way as it was before the next one begins.
      while (
        next < steps.length &&
        row < count &&
        round * seconds + steps[next].begin / 1000 <= time + 1e-9
      ) {
        now = movement(now, { ...steps[next], begin: round * seconds + steps[next].begin / 1000 });
        next += 1;
      }
      rows.push(now.at(time));
    }
    const last = rounds.at(-1);
    rounds.push(rows);
    if (last && rows.every((value: any, row: any) => Math.abs(value - last[row]) < near))
      return rounds;
  }
  return gap("The springs of the phases never begin two rounds alike");
}

/** The way through the phases once, and on until the last spring rests. */
function onceThrough(first: any, { steps, length }: Data, near: any) {
  const all = steps.reduce(movedOn, [{ begin: 0, at: () => first }]);
  const at = (time: any) => all.findLast(({ begin }: Data) => begin <= time + 1e-9).at(time);
  const rows = Array.from(
    { length: Math.ceil((length / 1000 + LONGEST) / STEP) },
    (_: any, row: any) => at(row * STEP),
  );
  let tail = rows.length;
  while (tail > 0 && !(Math.abs(rows[tail - 1] - first) > near)) tail--;
  const end = Math.max(tail, Math.ceil(length / 1000 / STEP));
  return rows.slice(0, end + 1);
}

function movedOn(all: any[], step: Data) {
  const begin = step.begin / 1000;
  return [...all, { begin, ...movement(all.at(-1), { ...step, begin }) }];
}

const thin = (rows: any, near: any) =>
  thinned(
    rows.map((value: any, row: any) => [row / (rows.length - 1), value]),
    near,
  ).map(([offset, value]: any) => ({ offset, value }));

/** The timings and keyframes of the value of a view that goes through `phases` with
 * `animations`, one for the way to each phase or null: without end, or `once` for a trigger. */
export function phaseMotion(fact: Data, timingOf: any) {
  const { once } = fact;
  const phases = listOf(fact, "phases");
  if (phases.length < 2) return [];
  const course = stepsOf({ ...fact, animations: listOf(fact, "animations") }, timingOf);
  const timing = {
    durationMs: course.length,
    ...(once ? {} : { iterations: "infinite" }),
    fill: "none",
  };
  if (!course.steps.some(({ timing: way }: Data) => way?.easing?.kind === "spring"))
    return course.length
      ? [{ timing, frames: framesOf(phases[0], course.steps, course.length) }]
      : [];
  if (phases.some((value: any) => typeof value !== "number"))
    gap("A spring that the next phase takes over needs values that are numbers");
  const near = SEEN * (Math.max(...phases) - Math.min(...phases));
  if (once) {
    const rows = onceThrough(phases[0], course, near);
    return [
      {
        timing: { ...timing, durationMs: (rows.length - 1) * STEP * 1000 },
        frames: thin(rows, near),
      },
    ];
  }
  const rounds = roundsOf(phases[0], course, near);
  const again = { timing, frames: thin(rounds.at(-1), near) };
  // The first rounds begin with springs that rest.
  const before = rounds.slice(0, -2);
  if (!before.length) return [again];
  const durationMs = before.length * course.length;
  const rows = before.flatMap((round: any, index: number) => (index ? round.slice(1) : round));
  return [
    { timing: { durationMs, fill: "none" }, frames: thin(rows, near) },
    { ...again, timing: { delayMs: durationMs, ...timing } },
  ];
}
