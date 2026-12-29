// The values of Flutter's animation objects at the moment on show. The motion
// table owns the curves of the source and the class of its gaps.
import { around } from "./appearance.mts";
import { curveOf } from "./motion-solvers.mts";
import { MotionGap } from "./motion-table.mts";
const ports = { curveOf, isGap: (error: unknown) => error instanceof MotionGap };
export const isAnimation = (rules: unknown, value: unknown): boolean =>
  around("isAnimation", ports, rules, value);
export const stoppedValue = (rules: unknown, value: unknown) =>
  around("stoppedValue", ports, rules, value);
export const withStoppedValues = (rules: unknown, node: unknown) =>
  around("withStoppedValues", ports, rules, node);
