// Follow only the named effect chain, leaving unrelated SDK arguments,
// callbacks and children with the host.
import { glowMotion } from "./motion-glow.mjs";
import { stretchMotion } from "./motion-stretch.mjs";
import { argumentsOf, isNode, motion } from "./motion-table.mjs";

function effects(key, value) {
  const seen = new Set();
  const chain = [];
  while (key && value !== undefined) {
    if (value === null || !isNode(value) || seen.has(value)) {
      chain.push(value === null ? null : false);
      break;
    }
    seen.add(value);
    chain.push(value.type);
    value = value.arguments?.[key];
  }
  return chain;
}

export function overscrollMotion(platform, rule, given, { impact, apiLevel, trigger }) {
  const values = argumentsOf(rule, given);
  const plan = motion({ scroll: "overscroll" }, {
    rule, apiLevel, chain: effects(rule.effect, values[rule.effect]),
    direction: values[rule.direction],
    shown: Object.fromEntries(Object.entries(rule.shown ?? {}).map(([side, key]) => [side, values[key]])),
    impact: impact ? { side: impact.side, velocity: impact.velocity, length: impact.length, pulled: impact.pulled } : undefined,
  });
  if (!plan) return [];
  const { stretch, ...sample } = plan;
  if (trigger !== undefined) sample.trigger = trigger;
  return [stretch ? stretchMotion(stretch, sample) : glowMotion(platform, rule.glow, values, sample)];
}
