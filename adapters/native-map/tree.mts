// Proof-tool API for the widget tree. The Rust pass consumes the original
// ordered calls and modifiers together, including their nested widgets.
import "./content.mts";
import { transfer } from "./inputs.mts";
const tree = (tree: string, value: object) =>
  transfer({ op: "widget", action: { tree } }, value) ?? undefined;
export const settled = (root: object) => tree("settle", root);
export const callRule = (platform: string, type: string, name: string) =>
  tree("call", { platform, type, name });
export const besideTarget = (view: { type?: string }, rule?: { holders?: object }) =>
  view.type && rule?.holders && Object.hasOwn(rule.holders, view.type)
    ? tree("tip", { view, rule })
    : view;
export const overlay = (place: string, items: unknown[]) => tree("overlay", { place, items });
export const isAnchored = (place: string) => tree("anchored", { place });
export const beside = (view: object, items: unknown[], options: object) =>
  tree("beside", { view, items, ...options });
export const aligned = (items: unknown[], alignment?: string) =>
  tree("aligned", { items, alignment });
export const standing = (view: object, alignment?: string) => tree("standing", { view, alignment });
export const menuPlace = (rule: object) => tree("menu", { rule });

type Found = { slots: Record<string, unknown[]> };
export function panes(found: Found, items: unknown[], { rule }: { rule: object }) {
  const slots: Found["slots"] | undefined = tree("panes", { items, rule });
  if (!slots) return false;
  for (const [key, values] of Object.entries(slots)) (found.slots[key] ??= []).push(...values);
}
export function column(found: Found, width: unknown, context: { rule: object; given: object }) {
  const slots = tree("column", { width, rule: context.rule, given: context.given });
  if (!slots) return false;
  Object.assign(found.slots, slots);
}
