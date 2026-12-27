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
type Pick = { index: number; path: string; keys: string[]; problem?: string };
type Control = {
  type?: string;
  platform: string;
  arguments?: { icon?: unknown; decoration?: unknown };
  facts?: (Argument & { path: string })[];
};
export function withFlutterStyles(node: Control, kind?: string) {
  const { platform, type, facts } = node;
  if (platform !== "flutter" || !type || !kind || !facts?.length) return node;
  const picks: Pick[] | null = call({
    flutter: "controlStyles",
    value: {
      type,
      kind,
      hasIcon: node.arguments?.icon != null,
      decorationRemoved: node.arguments?.decoration === null,
      facts,
    },
  });
  if (!picks) return node;
  return {
    ...node,
    facts: picks.map(({ index, path, keys, problem }) => {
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
      if (!keys.length && source.path === path) return source;
      let arg: Argument = source;
      for (const key of keys) arg = (arg.value as Record<string, Argument>)[key];
      return { ...source, path, value: arg.value, unit: arg.unit, problem: arg.problem };
    }),
  };
}
