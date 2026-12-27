// The host retains the original declarations and source objects. Rust
// returns indices into that list, including the origin of an omitted step.
import { call } from "../../adapters/native-map/rust.mts";

type Write = {
  property: string;
  from: unknown;
  value: { kind: string; value: unknown; unit?: string };
};

type Fact = { path: string; from: unknown; unit?: string; value?: unknown };

// The converter serializes and restores sources, so object identity alone
// cannot link a winning declaration to the resource its attribute resolved.
function span(from: unknown) {
  const { location } = (from ?? {}) as { location?: { file: string; start: number; end: number } };
  return location && JSON.stringify([location.file, location.start, location.end]);
}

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
  facts: Fact[] = [],
) {
  const inputs = new Map<string, Omit<Fact, "from">>();
  for (const { from, path, unit, value } of facts) {
    const key = span(from);
    if (key && typeof value === "number") inputs.set(key, { path, unit, value });
  }
  const declarations = style.map(({ property, value, from }) => {
    const key = span(from);
    return { property, value, input: key ? inputs.get(key) : undefined };
  });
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
