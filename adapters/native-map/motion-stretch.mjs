import { motion } from "./motion-table.mjs";

export const stretchFilter = (axis, strength) => motion({ solve: { sample: "filter" } }, { axis, strength });

export function stretchMotion(moves, { side, trigger, velocity, length, pulled }) {
  const run = motion({ solve: { sample: "stretch" } }, { moves, side, velocity, length, pulled });
  return { trigger, ...run };
}
