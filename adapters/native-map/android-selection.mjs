// The host owns environment reads, SDK objects and the provenance of a
// derived fact. The Rust reply selects the values and their order.
import { androidValue } from "./android-kinds.mjs";
import { Missing } from "./missing-fact.mjs";

export function selection(select, observations) {
  const plan = androidValue({ select }, observations);
  if (plan?.error) throw new Missing(plan.error);
  return plan;
}
