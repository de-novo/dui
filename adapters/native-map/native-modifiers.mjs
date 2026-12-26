// Keep the original SDK input and source on each replacement. A null
// plan retains the original declaration, an empty list removes it.
import { definingInput } from "./inputs.mts";
import { ruleFor } from "./style-facts.mjs";
import { resolve } from "./style-resolution.mjs";

export const EFFECTS = new Set(["opacity", "filter", "transform", "clipShape", "maskLayers", "blendMode", "visibility"]);

export function composeModifiers(results) {
  const modifiers = results.filter((r) => r.style && ruleFor(r.input ?? "")?.modifier === "inner-first");
  if (!modifiers.length) return results;
  const plan = resolve("modifiers", modifiers.map(({ input, index, style: { property, value } }) => ({
    input, index, property, value, defining: definingInput(input), effect: EFFECTS.has(property),
  })));
  const replaced = new Map();
  modifiers.forEach((result, i) => {
    const changes = plan[i];
    if (changes === null) return;
    const { style, input, index } = result;
    if (typeof changes === "string") {
      replaced.set(result, [{ unresolvedStyle: { ...style.from, reason: changes }, index, input, properties: [style.property] }]);
    } else {
      replaced.set(result, changes.map((change) => ({ ...result, style: { ...style, ...change } })));
    }
  });
  return results.flatMap((result) => replaced.get(result) ?? [result]);
}
