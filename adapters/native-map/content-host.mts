// Live rule objects, callbacks, and Node exceptions cannot cross JSON.
import { checkedProject } from "./rust.mts";
import { plan, returned } from "./observations.mts";
import { contentRules } from "./content.mts";
import { ACTIONS, partOf } from "./content-actions.mts";
import { Missing } from "./missing-fact.mts";
import { contentPlan } from "./widgets.mts";
const ports = {
  plan,
  returned,
  contentRules,
  contentPlan,
  actions: ACTIONS,
  partOf,
  read: readContent,
  set: () => new Set(),
  missing: (error: unknown) => error instanceof Missing,
  control: (item: { control?: unknown }) => item.control,
  concat: (before: unknown[], after: unknown[]) => [...before, ...after],
  slice: (children: unknown[], index: number, end: number) => children.slice(index, end),
  prepend: (style: unknown[], defaults: object) => style.unshift(...Object.entries(defaults)),
};
function project(name: string, a: unknown, b?: unknown, c?: unknown) {
  return checkedProject("widget_content", name, a, b, c, ports);
}
export function readContent(node: object, pass = "all", plan?: unknown) {
  return project("readContent", node, pass, plan);
}
export const defaultContent = (node: object) => project("defaultContent", node);
export const withSelected = (items: unknown[], select: unknown, kindOf: unknown) =>
  project("withSelected", items, select, kindOf);
export const withContentColors = (rules: unknown, node: object, context: object) =>
  project("withContentColors", rules, node, context);
export const asCall = (rules: unknown, item: unknown, texts: unknown) =>
  project("asCall", rules, item, texts);
