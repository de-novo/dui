// Keep the SDK gesture and view objects on the host. Only the bar's
// measured extent and the two widths that constrain its title are used.
import { argumentsOf, gap, isRecord, motion, own } from "./motion-table.mjs";
import { movementOf } from "./motion-simulations.mjs";

export function pulledBarMotion(platform, rule, given, fact) {
  const values = argumentsOf(rule, given);
  const effects = own(rule.pulled, fact.role) ?? gap("The part of the bar is not known", fact.role);
  const modes = values[rule.modes];
  if (modes === false) return [];
  if (!isRecord(fact.spec)) gap("How the scroller comes back is known only in playback");
  const path = movementOf(platform, fact.spec);
  const runs = motion({ solve: { sample: "bar" } }, {
    path, modes, effects, extent: fact.extent,
    container: fact.sizes?.container?.width, content: fact.sizes?.content?.width,
  });
  return runs.map((run) => ({ trigger: fact.trigger ?? { kind: "gesture" }, ...run }));
}
