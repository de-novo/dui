// Proof-tool API for the widget tree. The Rust pass consumes the original
// ordered calls and modifiers together, including their nested widgets.
import { changeRules, environmentInputs, nameIn, contentRules } from "./content.mts";
import { transfer } from "./inputs.mts";
const tree = (tree: string, value: object) =>
  transfer({ op: "widget", action: { tree } }, value) ?? undefined;
export const settled = (root: object) => tree("settle", root);
export const callRule = (platform: string, type: string, name: string) =>
  tree("call", { platform, type, name });
type Parent = { type?: string; platform: string; arguments?: object; theme?: object };
export function windowAt(view: View, parent: Parent, root: boolean) {
  const { platform, type, arguments: args, theme } = parent;
  const rules = changeRules(platform);
  if (
    !rules.windows &&
    !rules.tooltips?.holders?.[view.type ?? ""] &&
    !contentRules(platform, view.type ?? "", "").exact?.$opens
  )
    return [view, false];
  return tree("window", { platform, view, parent: { type, arguments: args, theme }, root });
}
export function arranged(platform: string, view: View, theme?: object) {
  const { windows, drawers, overflow, carousels, modelLists, lazyItems, movedBars } =
    changeRules(platform);
  return windows || drawers || overflow || carousels || modelLists || lazyItems || movedBars
    ? tree("arrange", { platform, view, theme })
    : view;
}
export const overlay = (place: string, items: unknown[]) => tree("overlay", { place, items });
export const isAnchored = (place: string) => tree("anchored", { place });
export const beside = (view: object, items: unknown[], options: object) =>
  tree("beside", { view, items, ...options });
export const standing = (view: object, alignment?: string) => tree("standing", { view, alignment });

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

// The host supplies ICU grapheme counts only. Rust chooses the text,
// counter, maximum and error state from the widget and its controller.
const segmenter = new Intl.Segmenter("en", { granularity: "grapheme" });
type View = { type?: string; arguments?: Record<string, unknown>; environment?: object };
function lengths(given: Record<string, unknown> = {}) {
  const out: Record<string, number> = Object.create(null);
  function count(v: unknown) {
    if (typeof v === "string" && /[^\x20-\x7e]/.test(v))
      out[v] = Array.from(segmenter.segment(v)).length;
  }
  for (const v of Object.values(given)) {
    count(v);
    if (v && typeof v === "object") Object.values((v as View).arguments ?? {}).forEach(count);
  }
  return out;
}
export function layout(platform: string, view: View | string) {
  const rules = changeRules(platform);
  if (
    typeof view === "string" ||
    (!Object.hasOwn(view, "result") &&
      ![rules.layouts, rules.replacedBy].some(
        (table) => table && view.type && Object.hasOwn(table, nameIn(platform, view.type, table)),
      ))
  )
    return view;
  return tree("layout", { platform, view });
}
export function contextual(platform: string, view: View, outer?: object) {
  const { type, arguments: args, environment } = view;
  const rules = changeRules(platform);
  if (
    !environment &&
    !Object.keys(outer ?? {}).length &&
    !rules.tabPages &&
    !rules.fieldCounter &&
    !rules.routeBars &&
    !rules.words?.holders?.[type ?? ""] &&
    !environmentInputs(platform).some((k) => args && Object.hasOwn(args, k))
  )
    return view;
  return tree("context", {
    platform,
    view,
    outer,
    lengths: rules.fieldCounter ? lengths(args) : undefined,
  });
}
export function implied(platform: string, view: View, screen: { language?: { source: string } }) {
  const bars = changeRules(platform).routeBars?.bars;
  if (!bars || !view.type || !Object.hasOwn(bars, nameIn(platform, view.type, bars))) return view;
  const reply = tree("implied", { platform, view });
  if (!reply) return view;
  const [item, language] = reply;
  if (language && screen.language?.source !== "default") screen.language = language;
  return item;
}
type Element = { kind: string; style?: object[] };
export function withoutLimit(children: Element[], style: object[], from: object) {
  if (!children.length || !style.length) return;
  const reply = tree("scroll", {
    items: children.map(({ kind, style }) => ({ kind, style })),
    style,
    from,
  });
  if (reply) for (const i of reply.indices) (children[i].style ??= []).push(reply.declaration);
}
export function selects(
  found: { selected?: object; numbers: { selecting?: number } },
  value: unknown,
  { rule }: { rule: object },
) {
  const patch = tree("selection", { value, rule });
  if (!patch) return false;
  if (patch.selected) found.selected = patch.selected;
  if (patch.selecting) found.numbers.selecting = patch.selecting;
}
export const selectsTexts = selects;
export function selectIn(screen: { textSelection?: object }, view: object, selected: object) {
  const result = tree("select", { view, selected, occupied: Boolean(screen.textSelection) });
  if (typeof result === "string") return result;
  if (result) screen.textSelection = result;
}

type ListView = View & {
  platform: string;
  slides?: object;
  facts?: object[];
  location: object;
  start?: object;
  pageCount?: number;
};
export function listContent(node: ListView, items: unknown[], style: object[]) {
  const { platform, type, facts, location, start, pageCount, slides, arguments: args } = node;
  if (!slides && !changeRules(platform).lazyItems) return [items, undefined, []];
  return tree("children", {
    platform,
    view: { type, arguments: args, facts, location, start, pageCount, slides },
    items,
    style,
  });
}

export const barSlots = (slots: object, kind: string, values: object) =>
  tree("bar", { slots, kind, values });
export const topItem = (items: object[], bar?: object) => tree("top", { items, bar });
export const tabItemNumbers = (bar?: object) => tree("tabNumbers", { bar });
export const tintColor = (view: unknown) => (view == null ? undefined : tree("tint", { view }));
export const rowLabel = (view: object, rule: object, color?: object) =>
  tree("label", { view, rule, color });
export const groundView = (view: unknown) => tree("ground", { view });
export const groundActions = {
  ground(
    found: Found,
    view: unknown,
    { rule, given }: { rule: { ground: string; by: string }; given: Record<string, unknown> },
  ) {
    const shown = tree("ground", { view, alignment: given[rule.by] });
    if (!shown) return false;
    found.slots[rule.ground] = [shown];
  },
};
