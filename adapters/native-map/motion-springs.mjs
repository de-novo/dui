// Motion solvers take numeric observations. SDK calls and the animation
// containing a spring stay with the host.
import { motion, solverValues } from "./motion-table.mjs";

export const dampedFrequency = (seconds, ratio, speed, rest) =>
  motion({ solve: "frequency" }, { seconds, ratio, speed, rest });

export const settlingSpring = (seconds, ratio, { speed, rest, critical } = {}) =>
  motion({ solve: "settle" }, { seconds, ratio, speed, rest, critical });

export const springOf = (platform, rule, values, seconds) =>
  motion({ solve: "spring" }, { platform, rule, values: solverValues(rule, values), seconds });

export const springAt = (spring, place, speed, seconds) =>
  motion({ solve: "at" }, { spring, place, speed, seconds });

export const creeps = (spring) => motion({ solve: "creeps" }, spring);

export const restingAfter = (spring, way, speed) =>
  motion({ solve: "resting" }, { spring, way, speed });

export const restSeconds = (spring, { distance, speed }, threshold) =>
  motion({ solve: "reach" }, { spring, distance, speed, threshold });
