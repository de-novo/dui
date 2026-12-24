// The value that the one track of a started animation gives at a time, for the tests that compare
// started values with what a toolkit shows: the clock of Web Animations with delays, fractional
// iterations, directions and a paused start.
import { between } from "./play-motion.mjs";

const numberIn = (value) => (["number", "length"].includes(value.kind) ? value.value : value.operations[0].translate.x.value);

/** Where one run of the animation is at `time`, as a time inside that run. */
function runTime({ delayMs = 0, durationMs, iterations = 1, direction = "normal", paused }, time) {
  const active = (paused ? 0 : time) - delayMs;
  if (durationMs === undefined) return Math.max(active, 0);
  if (active <= 0) return 0;
  const runs = Math.min(active / durationMs, iterations === "infinite" ? Infinity : iterations);
  const index = runs === iterations ? Math.ceil(runs) - 1 : Math.floor(runs);
  const share = runs - index;
  const isBack = (direction === "alternate" && index % 2 === 1) || direction === "reverse";
  return (isBack ? 1 - share : share) * durationMs;
}

/** The value of the one track of the one animation at `time`. */
export function valueAt({ timing, tracks: [track] }, time) {
  const [first, last] = [track.keyframes[0], track.keyframes.at(-1)].map(({ value }) => numberIn(value));
  if (timing.durationMs === 0) return time < (timing.delayMs ?? 0) ? first : last;
  const local = runTime(timing, time);
  // At the end of a run the last keyframe shows, also after two at the same offset.
  if (timing.durationMs !== undefined && local >= timing.durationMs && timing.iterations === undefined) return last;
  const [start, end, share] = between(track, timing, local);
  const [one, other] = [start, end].map(({ value }) => numberIn(value));
  return one + (other - one) * share;
}
