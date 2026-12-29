// Only the tools need this split. Keep SDK objects in Node until the
// style converter has read them, and apply Rust's edits to the same children.
import { transfer } from "./inputs.mts";

type Fact = { path: string; state?: string; value?: unknown };
type Part = { style?: object[] };
type Control = {
  kind: string;
  variant?: string;
  state?: string[];
  numbers?: object;
  parts?: Part[];
};
type Child = { kind: string; control?: Control; style?: object[] };
type Owner = { platform: string; kind: string };
const parts = (action: string, value: object) => transfer({ op: "parts", action }, value);

function composed(platform: string, type: string, facts: Fact[]): Record<number, string> {
  return facts.length ? parts("composed", { platform, type, paths: facts.map((f) => f.path) }) : {};
}

export function factsOfInner(platform: string, type: string, facts: Fact[] = []) {
  const paths = composed(platform, type, facts);
  return Object.entries(paths).map(([i, path]) => ({ ...facts[Number(i)], path }));
}

export function factsOfOuter(platform: string, type: string, facts: Fact[]) {
  const paths = composed(platform, type, facts);
  return facts.filter((_, i) => !Object.hasOwn(paths, i));
}

export function splitFacts({ platform, kind, state }: Owner & Control, facts: Fact[]) {
  const at = (i: number) => facts[i];
  const result = parts("split", {
    platform,
    kind,
    state,
    facts: facts.map(({ path, value }) => ({ path, value })),
  });
  return {
    facts: result.facts.map(at),
    rest: result.rest.map(at),
    told: result.told.map(at),
    numbers: result.numbers,
  };
}

export function controlParts(
  {
    platform,
    kind,
    facts,
    ...control
  }: Owner & {
    states?: string[];
    numbers?: object;
    variant?: string;
    icons?: string[];
    facts: Fact[];
  },
  convert: (facts: Fact[]) => object,
  children: Child[] = [],
) {
  const selected: number[] | null = parts("select", { platform, kind, facts });
  if (!selected) return;
  if (!selected.length) return { parts: [], open: [] };
  const result = parts("apply", {
    platform,
    kind,
    ...control,
    facts: selected.map((i) => ({
      path: facts[i].path,
      state: facts[i].state,
      converted: convert([facts[i]]),
    })),
    children: children.map(
      ({ control }) =>
        control && {
          kind: control.kind,
          state: control.state,
          variant: control.variant,
          numbers: control.numbers,
        },
    ),
  });
  for (const [i, edits] of Object.entries(result.items as Record<string, Part[]>)) {
    const item = children[Number(i)].control;
    if (item) item.parts = [...edits, ...(item.parts ?? [])];
  }
  return { parts: result.parts, open: result.open };
}

export function shownParts(list: Part[], type: string, control?: Control) {
  return list.length
    ? parts("shown", { parts: list, type, kind: control?.kind, state: control?.state })
    : { style: [], unresolvedStyle: [] };
}

export function withChildParts(list: Part[], children: Child[]) {
  if (!list.length) return list;
  const [rest, edits]: [number[], Record<string, number[]>] = parts("children", {
    parts: list,
    children: children.map((c) => c.kind),
  });
  for (const [key, indices] of Object.entries(edits)) {
    const child = children[Number(key)];
    child.style = [...(child.style ?? []), ...indices.flatMap((i) => list[i].style ?? [])];
  }
  return rest.map((i) => list[i]);
}
