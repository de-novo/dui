// Proof-tool API for the widget tree. The Rust pass consumes the original
// ordered calls and modifiers together, including their nested widgets.
import { changeRules, nameIn, contentRules } from "./content.mts";
import { transfer } from "./inputs.mts";
const tree = (tree: string, value: object) =>
  transfer({ op: "widget", action: { tree } }, value) ?? undefined;
export const settled = (root: object) => tree("settle", root);
export const callRule = (platform: string, type: string, name: string) =>
  tree("call", { platform, type, name });
type Parent = { type?: string; platform: string; arguments?: object; theme?: object };
import { checkedProject } from "./rust.mts";
const segmenter = new Intl.Segmenter("en", { granularity: "grapheme" });
const ports = {
  transfer,
  changeRules,
  nameIn,
  contentRules,
  graphemes: (s: string) => Array.from(segmenter.segment(s)).length,
};
const live = (op: string, ...args: unknown[]) =>
  checkedProject("tree_inputs", op, args, undefined, undefined, ports);
export const windowAt = (view: View, parent: Parent, root: boolean) =>
  live("window", view, parent, root);
export const arranged = (platform: string, view: View, theme?: object) =>
  live("arrange", platform, view, theme);
export const overlay = (place: string, items: unknown[]) => tree("overlay", { place, items });
export const isAnchored = (place: string) => tree("anchored", { place });
export const beside = (view: object, items: unknown[], options: object) =>
  live("beside", view, items, options);
export const standing = (view: object, alignment?: string) => tree("standing", { view, alignment });

type Found = { slots: Record<string, unknown[]> };
type View = { type?: string; arguments?: Record<string, unknown>; environment?: object };
type Element = { kind: string; style?: object[] };
export const panes = (found: Found, items: unknown[], context: { rule: object }) =>
  live("panes", found, items, context);
export const column = (found: Found, width: unknown, context: { rule: object; given: object }) =>
  live("column", found, width, context);
export const layout = (platform: string, view: View | string) => live("layout", platform, view);
export const contextual = (platform: string, view: View) => live("context", platform, view);
export const withoutLimit = (children: Element[], style: object[], from: object) =>
  live("scroll", children, style, from);
export const selects = (
  found: { selected?: object; numbers: { selecting?: number } },
  value: unknown,
  context: { rule: object },
) => live("selection", found, value, context);
export const selectsTexts = selects;
export const selectIn = (screen: { textSelection?: object }, view: object, selected: object) =>
  live("select", screen, view, selected);

type ListView = View & {
  platform: string;
  slides?: object;
  facts?: object[];
  location: object;
  start?: object;
  pageCount?: number;
};
export const listContent = (node: ListView, items: unknown[], style: object[]) =>
  live("items", node, items, style);

export const barSlots = (slots: object, kind: string, values: object) =>
  tree("bar", { slots, kind, values });
export const topItem = (items: object[], bar?: object) => tree("top", { items, bar });
export const tabItemNumbers = (bar?: object) => tree("tabNumbers", { bar });
export const tintColor = (view: unknown) => live("tint", view);
export const rowLabel = (view: object, rule: object, color?: object) =>
  tree("label", { view, rule, color });
export const groundView = (view: unknown) => tree("ground", { view });
export const groundActions = {
  ground(
    found: Found,
    view: unknown,
    context: { rule: { ground: string; by: string }; given: Record<string, unknown> },
  ) {
    return live("ground", found, view, context);
  },
};
