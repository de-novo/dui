// The application supplies the time/share pairs. The solver checks and
// normalizes the clock, including any final jump to the endpoint.
import { listOf, motion } from "./motion-table.mjs";

export function sampledTiming({ platform, rule, values }, unit) {
  const samples = listOf(values, rule.samples).map(([time, share]) => [time, share]);
  return motion({ solve: { sample: "samples" } }, { platform, samples, unit });
}
