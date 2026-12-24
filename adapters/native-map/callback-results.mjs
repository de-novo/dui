// What the app's own code returns for a laid-out size: the outline of a clipper, the height of
// each item, the constraints of a child. The caller runs that code and gives its result as
// `{ result }`; these rules never guess one. They are a group of their own, so that a report can
// say how much of a screen depends on such results.
import { Missing } from "./missing-fact.mjs";

/** What code of the app returned: the `result` of the value, or views that stand there without
 * one. `undefined` when the facts have only the code. */
export function returned(value) {
  if (value !== null && typeof value === "object" && Object.hasOwn(value, "result")) return value.result;
  return typeof value === "string" ? undefined : value;
}

export const callbackRules = {
  callback({ rule, read, near, like }) {
    const { value, path } = read.at(-1);
    if (value === null) return {};
    if (typeof value !== "object" || !("result" in value)) throw new Missing(`${path} is code of the app, and the facts do not include what it returns`);
    const { result } = value;
    if (rule.each) {
      if (!Array.isArray(result)) throw new Missing(`${path} gives one length for each item, and the facts do not include them all`);
      const axis = near("scrollDirection") ?? rule.axis;
      if (!axis) throw new Missing("It depends on the scroll axis, and the facts do not include scrollDirection");
      return { gives: result.map((item, index) => like(rule.gives[axis], item, { unit: "dp", on: `${rule.each}-${index + 1}` })) };
    }
    return { gives: [like(rule.gives, rule.as && result !== null ? { [rule.as]: result } : result)] };
  },

  /** The place that the app's code returns for a part. */
  callbackPlace({ rule, read, like }) {
    const { value, path } = read.at(-1);
    if (value === null) return {};
    const { dx, dy } = value?.result ?? {};
    if (!Number.isFinite(dx) || !Number.isFinite(dy)) throw new Missing(`${path} is code of the app, and the facts do not include the point it returns`);
    return { gives: [like(`${rule.gives}.left`, dx, { unit: "dp" }), like(`${rule.gives}.top`, dy, { unit: "dp" })] };
  },
};
