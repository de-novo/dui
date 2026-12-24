// An animation that the application computes itself, by the values it gave.
import { gap, listOf, numberOf } from "./motion-table.mjs";

/** The timing for `[time, share of the way]` samples in the order of time: straight from each to
 * the next, and at the end of the way when the last one is over. */
export function sampledTiming({ platform, rule, values }, unit) {
  const samples = listOf(values, rule.samples).map(([time, share]) => [numberOf(platform, time, "time") * unit, numberOf(platform, share, "share")]);
  const [length, last] = samples.at(-1) ?? [];
  if (!(length > 0)) gap("noDuration");
  if (samples[0][0] !== 0 || samples.some(([time], index) => index > 0 && time <= samples[index - 1][0])) gap("The samples do not begin at 0 or are not in the order of time");
  const points = samples.map(([time, share]) => ({ input: time / length, output: share }));
  if (last !== 1) points.push({ input: 1, output: 1 });
  return { timing: { durationMs: length, easing: { kind: "points", points } } };
}
