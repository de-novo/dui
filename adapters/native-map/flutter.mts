// Boundary for the Node proof tools. Source indices keep a rule's changes
// attached to the same facts, including two identical declarations.
import { call } from "./rust.mts";

const [operations, actions]: [string[], string[]] = call({ flutter: "names" });
type Scope = { rule: object; read: object[]; facts: object[]; environment: object[] };
function resolve({ rule, read, facts, environment }: Scope) {
  const ids = read.map((f) => facts.indexOf(f));
  const change = call({
    flutter: "surroundings",
    value: { rule, ids, facts, around: environment },
  });
  // Keep replacements at their original positions, including interleaved
  // declarations. Unchanged entries retain their host object identity.
  if (change.instead) {
    const replacements = change.instead;
    change.instead = new Map(ids.map((i) => [facts[i], [replacements[i] ?? facts[i]]]));
  }
  return change;
}

export const flutterRules = Object.fromEntries(operations.map((name) => [name, resolve]));

type Found = {
  slots: { content?: unknown[] };
  children: object[];
  numbers: Record<string, number>;
  handed: object[];
  bands?: unknown[];
};
type Widget = {
  platform: string;
  rule: object;
  speaker: { say(key: string): string };
  facts: object[];
  given: object;
};
function content(flutter: string) {
  return (found: Found, value: unknown, { platform, rule, given, speaker, facts }: Widget) => {
    const patch = call({ flutter, value: { value, given, rule, facts, platform } });
    if (!patch) return false;
    if (patch.bands) found.bands = patch.bands;
    Object.assign(found.numbers, patch.numbers);
    found.children.push(...patch.children);
    if (patch.content) {
      const content = (found.slots.content ??= []);
      content.push(...patch.content);
      for (const { key, uppercase } of patch.labels) {
        const word = speaker.say(key);
        content.push(uppercase ? word.toUpperCase() : word);
      }
    }
    for (const index of patch.handed) found.handed.push(facts[index]);
  };
}

export const flutterActions = Object.fromEntries(actions.map((name) => [name, content(name)]));

export function adapted(
  rules: { types: object } | undefined,
  node: { type: string },
  theme: object,
) {
  if (!rules?.types || !Object.hasOwn(rules.types, node.type)) return node;
  return call({ flutter: "adapt", value: { rules, node, theme } }) ?? node;
}

export function slotIcons(
  rule: object,
  data: string,
  facts: object[] | undefined,
  location: object,
) {
  return call({ flutter: "icons", value: { rule, data, facts, location } });
}

export function withWheelBands(control: object, slots: object, bands?: unknown[]) {
  if (!bands) return { control, slots };
  return call({ flutter: "wheels", value: { control, slots, bands } }) ?? undefined;
}

// Rust chooses the source and the path on its control. Reuse the original
// objects so SDK identity, source ranges and member problems survive the split.
type Argument = { value?: unknown; unit?: string; problem?: string };
type Pick = {
  index: number;
  path: string;
  keys: string[];
  problem?: string;
  replacement?: Argument;
  without?: string;
};
type Control = {
  type?: string;
  platform: string;
  arguments?: Record<string, unknown>;
  facts?: (Argument & { path: string })[];
};
export function withFlutterStyles(node: Control, kind?: string) {
  const { platform, type, facts } = node;
  if (platform !== "flutter" || !type || !kind || !facts?.length) return node;
  const decoration = node.arguments?.decoration as
    | { arguments?: Record<string, unknown> }
    | undefined;
  const picks: { facts: Pick[]; arguments: Record<string, unknown> } | null = call({
    flutter: "controlStyles",
    value: {
      type,
      kind,
      hasIcon: node.arguments?.icon != null,
      given: Object.keys(node.arguments ?? {}).filter((key) => node.arguments?.[key] != null),
      sizeStyle: node.arguments?.sizeStyle,
      hasLabel: decoration?.arguments?.label != null || decoration?.arguments?.labelText != null,
      decorationRemoved: node.arguments?.decoration === null,
      facts,
    },
  });
  if (!picks) return node;
  return {
    ...node,
    ...(Object.keys(picks.arguments).length
      ? { arguments: { ...node.arguments, ...picks.arguments } }
      : {}),
    facts: picks.facts.map(({ index, path, keys, problem, replacement, without }) => {
      const source = facts[index];
      // Rust rejected the holder itself, before selecting any stateful value.
      // A control must report that diagnostic even when the state is inactive.
      if (problem)
        return {
          ...source,
          value: undefined,
          state: undefined,
          problem: source.problem ?? problem,
        };
      if (replacement)
        return {
          ...source,
          path,
          value: replacement.value,
          unit: replacement.unit,
          problem: replacement.problem,
        };
      if (!keys.length && source.path === path) return source;
      let arg: Argument = source;
      for (const key of keys) arg = (arg.value as Record<string, Argument>)[key];
      const value = without
        ? Object.fromEntries(Object.entries(arg.value as object).filter(([key]) => key !== without))
        : arg.value;
      return { ...source, path, value, unit: arg.unit, problem: arg.problem };
    }),
  };
}
