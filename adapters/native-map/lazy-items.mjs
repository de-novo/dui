// The entries of a lazy list or grid of Compose: `items(…) { … }` in a `LazyColumn`, and the
// pages of a pager. Such a call is no element. The views that its code returned, one entry of
// `result` for each item, stand in the list themselves. `lazyItems` of rules/input/content says
// what each call names them.
import { returned } from "./callback-results.mjs";
import { startedAt } from "./start-items.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const BOX = "lazy item";
const lastName = (name) => name?.split(".").at(-1);

/** The fact that an item goes over several lanes. */
function spanOf(span, direction, { platform, location }) {
  const path = typeof span === "string" ? span : span?.api;
  return path && { platform, path, value: span.args ?? {}, parent: direction, from: { syntax: "inline", text: lastName(path), location } };
}

/** A box around the views of one item. In a list each of them is aligned across the list, in a
 * grid they lie over each other. */
function boxOf(views, { axis, layout, align }, more = []) {
  const across = layout === "over" ? [] : [["alignSelf", "stretch"], ["alignItems", align]];
  return { type: BOX, declares: [["display", "flex"], ["direction", layout === "over" ? "overlay" : axis], ...across, ...more], children: views };
}

/** One item: its only view, or a box with all of them. One without a view still has a place, with
 * the space or the cell that an item takes. */
function itemOf(views, span, container) {
  const shown = [views ?? []].flat(Infinity);
  const fact = spanOf(span, container.axis, container);
  const facts = fact ? [fact] : [];
  const [only] = shown;
  if (shown.length === 1 && !facts.length) return only;
  if (shown.length === 1 && typeof only !== "string") return { ...only, facts: [...(only.facts ?? []), ...facts], span: fact };
  return { ...boxOf(shown, container), ...(facts.length ? { facts } : {}) };
}

/** An item as a box of its own, which takes over the lanes of the one in it. */
function boxed(item, container) {
  if (item.type === BOX) return item;
  const { span, ...view } = typeof item === "string" ? { text: item } : item;
  if (!span) return boxOf([item], container);
  return { ...boxOf([{ ...view, facts: view.facts.filter((fact) => fact !== span) }], container), facts: [span] };
}

/** The items that a call adds. */
function itemsOf(child, rule, container) {
  const { [rule.one ?? rule.each]: code, span } = child.arguments ?? {};
  const place = { ...container, location: child.location ?? container.location };
  if (rule.one && code !== undefined) return [itemOf(code, returned(span) ?? span, place)];
  const results = returned(code);
  if (!Array.isArray(results)) return [{ type: child.type, location: child.location, unknown: `What the code of ${child.type} returns for its items is not known` }];
  const spans = returned(span);
  return results.map((views, at) => itemOf(views, spans?.[at], place));
}

/** The pages of a pager, each as long as the room for one. */
function pagesOf(node, { pages }, container) {
  const results = returned(own(node.arguments, pages));
  if (!Array.isArray(results)) return [{ type: "page", unknown: `What the code in ${pages} of ${node.type} returns is not known` }];
  const length = [container.axis === "row" ? "width" : "height", { kind: "length", value: 100, unit: "percent" }];
  return results.slice(0, node.pageCount ?? results.length).map((views) => boxOf([views ?? []].flat(Infinity), container, [length, ["shrink", 0]]));
}

const lengthIn = (style, property) => style.findLast((one) => one.property === property)?.value?.value;

/** The children of a container with the items of such calls in their place, and the one that it
 * starts at marked. `style` has the declarations of the container. */
export function withLazyItems(rules, node, children, { nameOf, location, style }) {
  const said = own(rules?.containers, lastName(node.type)) ?? rules?.containers[(node.facts ?? []).map(({ path }) => lastName(path)).find((name) => own(rules.containers, name))];
  if (!said) return children;
  const across = lengthIn(style, "alignItems") ?? "start";
  const container = { ...said, align: across, platform: rules.platform, location };
  const inside = children.flatMap((child) => {
    const rule = own(rules.calls, nameOf(child?.type, rules.calls));
    return rule ? itemsOf(child, rule, container) : [child];
  });
  const items = said.pages && Object.hasOwn(node.arguments ?? {}, said.pages) ? pagesOf(node, said, container) : inside;
  const spacing = lengthIn(style, said.axis === "row" ? "columnGap" : "rowGap");
  return startedAt(items, node.start, said, { make: (item) => boxed(item, container), spacing });
}
