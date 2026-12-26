// Keep the selected drawable and the node handles of the three pictures
// on the host. Only their keys and run clocks are needed for the swap.
import { gap, isRecord, motion } from "./motion-table.mjs";
import { vectorMotion } from "./motion-vectors.mjs";

export function chosen(transitions, fromId, toId) {
  const keys = transitions.map(({ fromId, toId, reversible }) => ({ fromId: String(fromId), toId: String(toId), reversible }));
  const hit = motion({ assemble: "choose" }, { transitions: keys, fromId: String(fromId), toId: String(toId) });
  return hit ? { transition: transitions[hit.index], reversed: hit.reversed } : undefined;
}

export function selectorMotion(fact, options, animate) {
  if (!Array.isArray(fact.transitions)) gap("The transitions of the selector are not known");
  if (fact.fromId === undefined || fact.toId === undefined) gap("The items that the state of the view goes between are a fact of the change");
  const found = chosen(fact.transitions, fact.fromId, fact.toId);
  if (!found) return [];
  const { drawable } = found.transition;
  if (!isRecord(drawable) || drawable.motion !== "animatedVector") gap("The drawable of the transition is not an animated vector", drawable?.type);
  const runs = vectorMotion({ ...drawable, platform: fact.platform, from: fact.from, trigger: fact.trigger, reversed: found.reversed }, options, animate);
  const { shown } = fact;
  const plan = motion({ assemble: "swap" }, { times: runs.map(({ timing }) => timing), shown: !!(shown?.from && shown?.to && shown?.transition) });
  return [...plan.map(({ key, ...animation }) => ({ node: shown[key], ...(fact.trigger ? { trigger: fact.trigger } : {}), ...animation })), ...runs];
}
