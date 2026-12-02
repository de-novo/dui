export type Json = string | number | boolean | null | Json[] | { [key: string]: Json };

export type SourceInputState = {
  slots?: Record<string, Json>;
  expressions?: Record<string, Json>;
  provenance?: {
    slots?: Record<string, string>;
    expressions?: Record<string, string>;
  };
};

export type SourceInputs = {
  defaultState?: string;
  states: Record<string, SourceInputState>;
};

export type SourceInputRenderContext = {
  state?: string;
  slotValues?: Record<string, Json>;
  expressionValues?: Record<string, Json>;
};

function record(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function jsonValues(value: unknown, context: string): Record<string, Json> | undefined {
  if (value === undefined) return undefined;
  if (!record(value)) throw Error(`Invalid source input ${context}`);
  for (const key of Object.keys(value))
    if (!key) throw Error(`Invalid empty source input ${context} key`);
  return value as Record<string, Json>;
}

function provenanceValues(value: unknown, context: string): Record<string, string> | undefined {
  if (value === undefined) return undefined;
  if (!record(value)) throw Error(`Invalid source input provenance ${context}`);
  for (const [key, text] of Object.entries(value)) {
    if (!key) throw Error(`Invalid empty source input provenance ${context} key`);
    if (typeof text !== "string" || !text)
      throw Error(`Invalid source input provenance ${context} value`);
  }
  return value as Record<string, string>;
}

/** Decode the immutable reviewer-supplied input archive. Unknown or malformed input is not repaired. */
export function decodeSourceInputs(raw: unknown): SourceInputs {
  if (!record(raw) || !record(raw.states)) throw Error("Invalid source inputs");
  const states: Record<string, SourceInputState> = {};
  for (const [state, entry] of Object.entries(raw.states)) {
    if (!state || !record(entry)) throw Error("Invalid source input state");
    if (entry.provenance !== undefined && !record(entry.provenance))
      throw Error("Invalid source input provenance");
    const provenance = entry.provenance;
    states[state] = {
      slots: jsonValues(entry.slots, "slot"),
      expressions: jsonValues(entry.expressions, "expression"),
      ...(provenance
        ? {
            provenance: {
              slots: provenanceValues(provenance.slots, "slot"),
              expressions: provenanceValues(provenance.expressions, "expression"),
            },
          }
        : {}),
    };
  }
  const defaultState = typeof raw.defaultState === "string" ? raw.defaultState : undefined;
  if (defaultState !== undefined && !states[defaultState])
    throw Error("Invalid default source input state");
  return { defaultState, states };
}

const emptyContext: SourceInputRenderContext = Object.freeze({});
const contextCache = new WeakMap<SourceInputs, Map<string, SourceInputRenderContext>>();

/** Resolve the viewer's selected state. The reserved `default` state is the first-visit
 * layer underneath the declared default state; other named states stay exact. An unknown
 * explicit state selects no values. Results are cached by immutable input document so stable
 * card props do not invalidate unrelated map renders.
 */
export function sourceInputContext(
  inputs: SourceInputs | undefined,
  requestedState: string | null,
): SourceInputRenderContext {
  if (!inputs) return emptyContext;
  const state =
    requestedState === null
      ? inputs.defaultState
      : requestedState === "default"
        ? (inputs.defaultState ?? "default")
        : requestedState;
  if (!state || !inputs.states[state]) return emptyContext;
  const cached = contextCache.get(inputs);
  const hit = cached?.get(state);
  if (hit) return hit;
  const selected = inputs.states[state];
  const mockState = state.startsWith("mock:");
  const layer = inputs.defaultState === state || mockState ? inputs.states.default : undefined;
  const declaredDefault =
    mockState && inputs.defaultState && inputs.defaultState !== "default"
      ? inputs.states[inputs.defaultState]
      : undefined;
  const measuredSlots = new Set(
    Object.entries(selected.provenance?.slots ?? {})
      .filter(([, provenance]) => provenance.startsWith("measured:"))
      .map(([slot]) => slot),
  );
  const layeredSlots = () => {
    if (!((layer && layer !== selected) || declaredDefault)) return selected.slots;
    if (!mockState) return { ...layer?.slots, ...selected.slots };
    const values: Record<string, Json> = { ...selected.slots };
    for (const [slot, value] of Object.entries(layer?.slots ?? {})) {
      if (!measuredSlots.has(slot)) values[slot] = value;
    }
    return { ...values, ...declaredDefault?.slots };
  };
  const layeredExpressions = () => {
    if (!((layer && layer !== selected) || declaredDefault)) return selected.expressions;
    if (!mockState) return { ...layer?.expressions, ...selected.expressions };
    return { ...selected.expressions, ...layer?.expressions, ...declaredDefault?.expressions };
  };
  const context = {
    state,
    slotValues: layeredSlots(),
    expressionValues: layeredExpressions(),
  };
  if (cached) cached.set(state, context);
  else contextCache.set(inputs, new Map([[state, context]]));
  return context;
}
