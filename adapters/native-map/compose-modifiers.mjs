// Each edit addresses a declaration by position. Keep the original input,
// source and callback identity even when an addition reuses a layer.
import { withLayers } from "./drawing.mts";
import { ruleFor } from "./style-facts.mjs";
import { androidValue } from "./android-kinds.mjs";

function observe(results, facts) {
  return results.map(({ input, index, style, placeholder }) => {
    const rule = ruleFor(input ?? "");
    return {
      index, input, placeholder, path: facts[index]?.path,
      outer: rule?.modifier === "outer-first", append: style?.value.kind === "tracks" && !!rule?.appends,
      property: style?.property, value: style?.value,
    };
  });
}

function apply(results, changes) {
  return results.flatMap((result, i) => {
    const change = changes[i];
    if (change === null) return [result];
    if (!change) return [];
    const { input, index, style } = result;
    if (change.error) return [{ unresolvedStyle: { ...style.from, reason: change.error }, index, input, properties: [style.property] }];
    return [{ ...result, style: { ...style, ...change } }];
  });
}

export function arrangeModifiers(results, facts) {
  const initial = observe(results, facts);
  if (initial.some((r) => r.append)) results = apply(results, androidValue({ select: "append" }, initial));
  results = withLayers(results);
  const items = observe(results, facts);
  if (!items.some((r) => r.outer && r.property)) return { results, facts };
  const { changes, outside } = androidValue({ select: "compose" }, items);
  return {
    results: apply(results, changes),
    facts: facts.map((fact, i) => outside.includes(i) ? { ...fact, path: "outer padding" } : fact),
  };
}
