// The host retains the original declarations and source objects. Rust
// returns indices into that list, including the origin of an omitted step.
import { call } from "../../adapters/native-map/rust.mts";

type Write = {
  property: string;
  from: unknown;
  value: { kind: string; value: unknown; unit?: string };
};

type Plan = {
  replace: [number, Write["value"]][];
  append: [number, string, Write["value"]][];
  unresolved: [number, string][];
};

export function textSizing(
  style: Write[],
  tag: string,
  attributes: Record<string, string>,
  density?: number,
  unresolvedStyle?: unknown[],
) {
  const declarations = style.map(({ property, value }) => ({ property, value }));
  const plan: Plan = call({
    android: "textSizing",
    value: { tag, attributes, density, style: declarations },
  });
  for (const [index, value] of plan.replace) style[index].value = value;
  for (const [index, property, value] of plan.append)
    style.push({ property, value, from: style[index].from });
  for (const [index, reason] of plan.unresolved)
    unresolvedStyle?.push({ ...(style[index].from as object), reason });
}
