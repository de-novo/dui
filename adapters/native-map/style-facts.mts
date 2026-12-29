// Live readers operate on the original source records. The Rust service
// chooses the requested fields and their precedence.
import { call, checkedProject } from "./rust.mts";
import registry from "../../rules/input/native.v1.json" with { type: "json" };
import {
  shapeDeclaration,
  outlineGap,
  SHAPE_KINDS,
  inputGroups,
  definingInput,
  hasArguments,
  hasOnly,
} from "./inputs.mts";
import { groups as drawingGroups } from "./drawing.mts";
import { RELATIVE_GROUPS } from "./geometry.mts";
import {
  ANDROID_GROUPS,
  ANDROID_KINDS,
  convertAndroid,
  modelGap,
  NOTHING,
  convertView,
  VIEW_KINDS,
} from "./android-host.mts";
import { resolve } from "./observations.mts";
const ports = {
  cache: {},
  none: null,
  registry: registry.entries,
  definingInput,
  hasArguments,
  hasOnly,
  resolve,
  shapeDeclaration,
  outlineGap,
  modelGap,
  convertAndroid,
  convertView,
  shapes: SHAPE_KINDS,
  android: ANDROID_KINDS,
  views: VIEW_KINDS,
  nothing: NOTHING,
  groups: {
    ...inputGroups,
    ...ANDROID_GROUPS,
    ...RELATIVE_GROUPS,
    ...drawingGroups(convertAndroid),
  },
  declarations: call({ kind: "$declarationGroups" }),
  string: String,
  serialize: JSON.stringify,
  kind: (v: unknown) => typeof v,
  set: () => new Set(),
  has: (set: Set<unknown>, key: unknown) => set.has(key),
  add: (set: Set<unknown>, key: unknown) => set.add(key),
  remove: (row: Record<string, unknown>, key: string) => delete row[key],
  fail: (message: string) => {
    throw new Error(message);
  },
  declaration: (action: string, value: unknown, shadow: boolean) =>
    call({ reader: { op: "declaration", action }, value }, shadow ? shadowField : undefined),
  siblings:
    (plan: object, facts: object[], others: object[]) =>
    (input: unknown, options?: object): unknown =>
      project("siblings", { plan, facts, others }, input, options),
  sibling: (fact: { siblings?: (...args: unknown[]) => unknown }, args: unknown[]) =>
    fact.siblings?.(...args),
};
function shadowField(_: string, value: unknown) {
  return project("shadowField", value);
}
function project(action: string, a?: unknown, b?: unknown, c?: unknown) {
  return checkedProject("style_records", action, a, b, c, ports);
}
export const inputWrites = (input: string): { property: string }[] => project("inputWrites", input);
export const ruleFor = (input: string): Record<string, unknown> | undefined =>
  project("ruleFor", input);
export const unresolvedValue = (from: object, reason: string) =>
  project("unresolvedValue", from, reason);
export const prepareOptionalRecord = (fact: object) => project("prepareOptionalRecord", fact);
export const convertNativeStyle = (fact: object, consumed?: Set<unknown>) =>
  project("convertNativeStyle", fact, consumed);
export const convertNativeStyles = (
  facts: object[],
  sourceForGroup?: unknown,
  others: object[] = [],
) => project("convertNativeStyles", facts, sourceForGroup, others);
