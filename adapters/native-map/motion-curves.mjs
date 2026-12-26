import { motion } from "./motion-table.mjs";

/** The curve turned by half a turn, `1 − f(1 − t)`. */
export function flipped(easing) {
  if (easing.kind === "linear") return easing;
  return easing.kind === "flipped" ? easing.easing : { kind: "flipped", easing };
}

export const curveOf = (platform, value) => motion("curve", { platform, value });
