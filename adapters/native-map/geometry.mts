// Live placement callbacks and model records share JS object identity.
import registry from "../../rules/input/native.v1.json" with { type: "json" };
import { place } from "./observations.mts";
import { definingInput } from "./inputs.mts";
import { checkedProject } from "./rust.mts";
const ports = {
  place,
  definingInput,
  registry: registry.entries,
  cache: {},
  none: null,
  entries: (map: Map<unknown, unknown>) => [...map],
  map: () => new Map(),
  put: (map: Map<unknown, unknown>, key: unknown, value: unknown) => map.set(key, value),
  has: (set: Set<unknown>, key: unknown) => set.has(key),
  omit: (v: object, key: PropertyKey) => {
    const out: Record<PropertyKey, unknown> = { ...v };
    delete out[key];
    return out;
  },
  cycle: () => {
    throw new RangeError("Maximum call stack size exceeded");
  },
};
const project = (action: string, a: unknown, b?: unknown, c?: unknown) =>
  checkedProject("view_geometry", action, a, b, c, ports);
export const placeChildren = (elements: object[], views: object[], sides: unknown[]) =>
  project("placeChildren", elements, views, sides);
export const clipAtPadding = (element: object, view: object, convert: unknown) =>
  project("clipAtPadding", element, view, convert);
export const isSiblingRule = (name: unknown) => project("isSiblingRule", name);
export const marginsOf = (read: unknown, direction?: unknown) =>
  project("marginsOf", read, direction);
export const siblingConstraint = (rules: unknown, read: unknown, direction?: unknown) =>
  project("siblingConstraint", rules, read, direction);
export const siblingFacts = (elements: object[], directions: unknown[]) =>
  project("siblingFacts", elements, directions);
export const anchoredViews = (elements: object[], directions: unknown[], types: unknown[]) =>
  project("anchoredViews", elements, directions, types);
export const RELATIVE_GROUPS = {
  siblingEdges: [
    (entries: unknown) => project("siblingEdges", entries),
    project("unknownSibling", null),
  ],
};
export const withOwnConstraints = (root: object) => project("withOwnConstraints", root);
export const withModelNames = (elements: object[], ids: Map<unknown, unknown>) =>
  project("withModelNames", elements, ids);
export const alignmentDimensions = (facts: object[], conflicts?: Set<number>) =>
  project("alignmentDimensions", facts, conflicts);
