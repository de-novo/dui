// An animation of UIKit that starts while another one moves the same property (source model §9).
// Measured with scripts/platforms/uikit-motion-host/Interrupted.swift.
import { ruleOf } from "./motion-table.mjs";

const CURRENT = "beginFromCurrentState";

/** Whether the application asked to begin with what shows. */
function beginsFromCurrent({ takesOver }, given = {}) {
  const asked = [given[takesOver]].flat();
  return asked.some((option) => option === true || String(option).split(".").at(-1) === CURRENT);
}

/** The ends of an animation. `from` is where the one before it was going to and `shown` what it
 * has reached. Without `beginFromCurrentState` the property jumps to where it was going. A place is
 * different: both animations add up, so it goes on from where it is with and without the option. */
export function takenOver({ platform, input, values, spec }) {
  if (values?.shown === undefined) return { values };
  const { from, to, shown } = values;
  const rule = ruleOf(platform, "timings", spec.type);
  if (!rule?.takesOver) return { values: { from: shown, to } };
  if (rule.kind !== "keyframes" && ruleOf(platform, "properties", input)?.placed) return { values: { from: from - to, to: 0 }, additive: true };
  return { values: { from: beginsFromCurrent(rule, spec.arguments) ? shown : from, to } };
}
