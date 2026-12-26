// The way a box takes from one laid-out place to another, where a platform bends it (source
// model §9, `geometry.path`).
import { argumentsOf, gap, isNode, motion, numberOf, ruleOf } from "./motion-table.mjs";

export const cubicOf = (segment, from) => motion({ solve: "cubic" }, { segment, from });

/** The `path` of a geometry change for a name or call of the source, or nothing for a
 * straight way. `segments` gives the segments of path data, or the reason why there are none. */
export function pathOf(platform, call, { segments } = {}) {
  if (call === undefined || call === null) return undefined;
  const name = isNode(call) ? call.type : call;
  const rule = (typeof name === "string" && ruleOf(platform, "paths", name)) || gap("The way the box takes is not known", typeof name === "string" ? name : undefined);
  if (rule.open) gap(rule.open, name);
  if (rule.straight) return undefined;
  const values = argumentsOf(rule, call.arguments);
  const { kind, ...fields } = rule.curve;
  if (rule.data) {
    const data = values[rule.data];
    if (typeof data !== "string") gap("A motion value is not known", rule.data);
    return { curve: { kind, segments: motion({ solve: "pattern" }, segments(data)) }, ...(rule.points ? { points: rule.points } : {}) };
  }
  const read = (value) => (typeof value === "string" && value.startsWith("$") ? numberOf(platform, values[value.slice(1)], value.slice(1)) : value);
  const curve = { kind, ...Object.fromEntries(Object.entries(fields).map(([field, value]) => [field, read(value)])) };
  return { curve, ...(rule.points ? { points: rule.points } : {}) };
}
