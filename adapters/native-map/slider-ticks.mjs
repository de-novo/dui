// The ticks of a slider that lists the value of each one. UIKit draws a number of ticks at
// even distances, so a list with other distances is not understood.
import { ungrouped } from "./entry-groups.mjs";

const isNear = (a, b, range) => Math.abs(a - b) <= range * 1e-6;

/** `evenTicks` names the number of ticks from one end of the range to the other. */
export function evenTicks(found, value, { rule, given }) {
  const values = ungrouped(value, rule.groups).map((tick) => tick?.arguments?.[rule.at]);
  const [lowest, highest] = given[rule.within] ?? [0, 1];
  const step = (highest - lowest) / (values.length - 1);
  if (values.length < 2 || !values.every((one, index) => Number.isFinite(one) && isNear(one, lowest + index * step, highest - lowest))) return false;
  found.numbers[rule.evenTicks] = values.length;
}
