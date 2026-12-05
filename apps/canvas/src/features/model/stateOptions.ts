import type { Model } from "./modelDocument";
import type { SourceInputs, SourceInputState } from "./sourceInputs";

export type SourceStateProvenance = {
  input: string;
  inputLabel: string;
  text: string;
};

export type SourceStateOption = {
  value: string;
  label: string;
  kind: "default" | "declared" | "mock";
  input?: string;
  inputLabel?: string;
  measured?: boolean;
  provenance: SourceStateProvenance[];
  searchText: string;
};

export type SourceStateGroup = {
  id: string;
  kind: "declared" | "input" | "combined";
  input?: string;
  inputLabel?: string;
  items: SourceStateOption[];
};

export type SourceStateOptions = {
  groups: SourceStateGroup[];
  options: SourceStateOption[];
  defaultValue: string;
};

type ReachableInputs = {
  components: Set<string>;
  slots: Set<string>;
  expressions: Set<string>;
};

const reachabilityCache = new WeakMap<Model, Map<string, ReachableInputs>>();

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function visitRecords(value: unknown, visit: (record: Record<string, unknown>) => void) {
  const seen = new Set<object>();
  const recur = (current: unknown) => {
    if (Array.isArray(current)) {
      for (const item of current) recur(item);
      return;
    }
    if (!isRecord(current) || seen.has(current)) return;
    seen.add(current);
    visit(current);
    for (const child of Object.values(current)) recur(child);
  };
  recur(value);
}

function componentMap(model: Model) {
  return new Map((model.components ?? []).map((component) => [component.id, component]));
}

function reachableInputsUncached(model: Model, rootComponent: string): ReachableInputs {
  const componentsById = componentMap(model);
  const components = new Set<string>();
  const slots = new Set<string>();
  const expressions = new Set<string>();
  const queue = [rootComponent];
  while (queue.length > 0) {
    const id = queue.shift()!;
    if (components.has(id)) continue;
    const component = componentsById.get(id);
    if (!component) continue;
    components.add(id);
    for (const slot of component.slots ?? []) {
      slots.add(slot.id);
      visitRecords(slot.initial, (record) => {
        if (record.kind === "opaque" && typeof record.text === "string")
          expressions.add(record.text);
      });
    }
    visitRecords(component.root, (record) => {
      if (record.kind === "opaque" && typeof record.text === "string") expressions.add(record.text);
      if (
        record.kind === "instance" &&
        typeof record.component === "string" &&
        !components.has(record.component)
      )
        queue.push(record.component);
    });
  }
  return { components, slots, expressions };
}

/** Slots and opaque expression keys visible in a screen's recursive component closure. */
export function reachableInputs(model: Model, rootComponent: string | undefined): ReachableInputs {
  const empty: ReachableInputs = {
    components: new Set(),
    slots: new Set(),
    expressions: new Set(),
  };
  if (!rootComponent) return empty;
  let byComponent = reachabilityCache.get(model);
  if (!byComponent) reachabilityCache.set(model, (byComponent = new Map()));
  const cached = byComponent.get(rootComponent);
  if (cached) return cached;
  const resolved = reachableInputsUncached(model, rootComponent);
  byComponent.set(rootComponent, resolved);
  return resolved;
}

function intersects(keys: readonly string[] | undefined, reachable: Set<string>) {
  return keys?.some((key) => reachable.has(key)) === true;
}

function stateTouches(state: SourceInputState, inputs: ReachableInputs) {
  return (
    intersects(Object.keys(state.slots ?? {}), inputs.slots) ||
    intersects(Object.keys(state.expressions ?? {}), inputs.expressions)
  );
}

/** Compact input name shown for a stable slot id such as `src/App.tsx#App.session`. */
export function inputLabelForSlot(slotId: string) {
  const hash = slotId.lastIndexOf("#");
  return hash >= 0 ? slotId.slice(hash + 1) : slotId;
}

function mockVariantLabel(state: string, inputLabel: string) {
  const prefix = `mock:${inputLabel}-`;
  let label = state.startsWith(prefix) ? state.slice(prefix.length) : state.slice(5);
  label = label.replace(/^([A-Za-z_$][\w$]*)-/, "$1: ").replaceAll("-", " ");
  return label || state;
}

function provenanceFor(
  state: SourceInputState,
  slots: readonly string[],
  expressions: readonly string[],
): SourceStateProvenance[] {
  return [
    ...slots.flatMap((input) => {
      const text = state.provenance?.slots?.[input];
      return text ? [{ input, inputLabel: inputLabelForSlot(input), text }] : [];
    }),
    ...expressions.flatMap((input) => {
      const text = state.provenance?.expressions?.[input];
      return text ? [{ input, inputLabel: input, text }] : [];
    }),
  ];
}

function option(
  value: string,
  label: string,
  kind: SourceStateOption["kind"],
  extra: Partial<Pick<SourceStateOption, "input" | "inputLabel" | "measured" | "provenance">> = {},
): SourceStateOption {
  const searchText = [
    value,
    label,
    extra.input,
    extra.inputLabel,
    ...(extra.provenance ?? []).flatMap((p) => [p.input, p.inputLabel, p.text]),
  ]
    .filter((part): part is string => typeof part === "string" && part.length > 0)
    .join("\n")
    .toLowerCase();
  return { value, label, kind, provenance: [], ...extra, searchText };
}

/** Case-insensitive search. Every whitespace-separated term must match somewhere. */
export function sourceStateMatches(item: SourceStateOption | undefined, query: string): boolean {
  if (!item) return false;
  const terms = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  return terms.every((term) => item.searchText.includes(term));
}

/**
 * State choices for one screen. The first option is the expansion default: the declared
 * `defaultState` when one exists (with the first-visit layer underneath), otherwise the
 * reserved `default` state. Mock states are grouped by the exact reachable slot they supply.
 */
export function sourceStateOptions(
  model: Model | undefined,
  inputs: SourceInputs | undefined,
  rootComponent: string | undefined,
): SourceStateOptions | undefined {
  if (!model || !inputs || !rootComponent) return undefined;
  const reachable = reachableInputs(model, rootComponent);
  const defaultValue = inputs.defaultState ?? "default";
  const declaredItems = [
    option(defaultValue, defaultValue, "default", {
      provenance: provenanceFor(
        inputs.states[defaultValue] ?? {},
        Object.keys(inputs.states[defaultValue]?.slots ?? {}).filter((key) =>
          reachable.slots.has(key),
        ),
        Object.keys(inputs.states[defaultValue]?.expressions ?? {}).filter((key) =>
          reachable.expressions.has(key),
        ),
      ),
    }),
  ];
  const declaredNames = Object.keys(inputs.states)
    .filter(
      (name) =>
        !name.startsWith("mock:") &&
        name !== "default" &&
        name !== inputs.defaultState &&
        stateTouches(inputs.states[name]!, reachable),
    )
    .sort((a, b) => a.localeCompare(b));
  for (const name of declaredNames) declaredItems.push(option(name, name, "declared"));

  const mockGroups = new Map<string, SourceStateGroup>();
  const combined: SourceStateGroup = {
    id: "mock:combined",
    kind: "combined",
    items: [],
  };
  for (const [name, state] of Object.entries(inputs.states)) {
    if (!name.startsWith("mock:")) continue;
    const slots = Object.keys(state.slots ?? {}).filter((key) => reachable.slots.has(key));
    const expressions = Object.keys(state.expressions ?? {}).filter((key) =>
      reachable.expressions.has(key),
    );
    if (slots.length === 0 && expressions.length === 0) continue;
    const provenance = provenanceFor(state, slots, expressions);
    const measured = provenance.some((line) => line.text.startsWith("measured:"));
    if (!name.startsWith("mock:combined-") && slots.length === 1 && expressions.length === 0) {
      const input = slots[0]!;
      const inputLabel = inputLabelForSlot(input);
      const item = option(name, mockVariantLabel(name, inputLabel), "mock", {
        input,
        inputLabel,
        measured,
        provenance,
      });
      const id = `mock-input:${input}`;
      let group = mockGroups.get(id);
      if (!group) {
        group = { id, kind: "input", input, inputLabel, items: [] };
        mockGroups.set(id, group);
      }
      group.items.push(item);
    } else {
      const label = name.startsWith("mock:combined-")
        ? name.slice("mock:combined-".length).replaceAll("-", " ")
        : name;
      combined.items.push(
        option(name, label, "mock", {
          measured,
          provenance,
        }),
      );
    }
  }
  for (const group of mockGroups.values())
    group.items.sort((a, b) => a.value.localeCompare(b.value));
  combined.items.sort((a, b) => a.value.localeCompare(b.value));
  const inputGroups = [...mockGroups.values()].sort((a, b) =>
    (a.inputLabel ?? "").localeCompare(b.inputLabel ?? ""),
  );
  if (combined.items.length > 0) inputGroups.push(combined);
  if (declaredItems.length <= 1 && inputGroups.every((group) => group.items.length === 0))
    return undefined;
  const groups: SourceStateGroup[] = [
    { id: "declared", kind: "declared", items: declaredItems },
    ...inputGroups,
  ];
  const options = groups.flatMap((group) => group.items);
  return { groups, options, defaultValue };
}

/** The option represented by the URL state. `default` and the declared default share one row. */
export function activeSourceStateOption(
  choices: SourceStateOptions | undefined,
  requestedState: string | null | undefined,
): SourceStateOption | undefined {
  if (!choices) return undefined;
  const canonical =
    requestedState === null || requestedState === undefined || requestedState === "default"
      ? choices.defaultValue
      : requestedState;
  const match = choices.options.find((item) => item.value === canonical);
  if (match) return match;
  if (requestedState?.startsWith("mock:"))
    return choices.options.find((item) => item.value === choices.defaultValue);
  return undefined;
}
