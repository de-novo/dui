// The ticks of a slider that lists the value of each one. UIKit draws a number of ticks at
// even distances, so a list with other distances is not understood.
import { ungrouped } from "./entry-groups.mjs";

const isNear = (a, b, range) => Math.abs(a - b) <= range * 1e-6;

/** `evenTicks` names the number of ticks from one end of the range to the other, and `shownAs`
 * the variant of the control that has them. */
export function evenTicks(found, value, { rule, given }) {
  const values = ungrouped(value, rule.groups).map((tick) => tick?.arguments?.[rule.at]);
  const [lowest, highest] = given[rule.within] ?? [0, 1];
  const step = (highest - lowest) / (values.length - 1);
  if (values.length < 2 || !values.every((one, index) => Number.isFinite(one) && isNear(one, lowest + index * step, highest - lowest))) return false;
  marked(found, rule.evenTicks, values.length, rule);
}

function marked(found, name, count, { shownAs }) {
  found.numbers[name] = count;
  if (shownAs) found.variant = shownAs;
}

/** `stepTicks`: SwiftUI marks every step of a slider on macOS. How it places steps that do not
 * end at the end of the range is not known. `by` names the argument with the step where another one
 * asks for the marks: on iOS a closure for the label of each mark, which marks every step whatever
 * it returns. */
export function stepTicks(found, value, { rule, given }) {
  const step = rule.by ? given[rule.by] : value;
  const [lowest, highest] = given[rule.within] ?? [0, 1];
  const steps = (highest - lowest) / step;
  if (!(step > 0) || !isNear(steps, Math.round(steps), steps)) return false;
  marked(found, rule.stepTicks, Math.round(steps) + 1, rule);
}
