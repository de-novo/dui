// A fling reuses the easing object that the source supplied.
import { motion, solverValues } from "./motion-table.mjs";

export const decayOf = ({ platform, rule, values }) =>
  motion({ solve: "decay" }, { platform, rule, values: solverValues(rule, values), steady: !!(rule.steady && values[rule.steady]) });

export function flingOf({ platform, rule, values }, curve) {
  const { timing, distance, moving } = motion({ solve: "fling" }, { platform, rule, values: solverValues(rule, values) });
  if (moving) timing.easing = curve;
  return { timing, distance };
}
