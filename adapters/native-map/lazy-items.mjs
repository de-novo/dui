// The entries of a lazy list or grid of Compose: `items(…) { … }` in a `LazyColumn`. Such a call
// is no element. The views that its code returned, one entry of `result` for each item, stand in
// the list themselves. `lazyItems` of rules/input/content says what each call names them.
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const lastName = (name) => name?.split(".").at(-1);

/** The fact that an item goes over several lanes. */
function spanOf(span, direction, { platform, location }) {
  const path = typeof span === "string" ? span : span?.api;
  return path && { platform, path, value: span.args ?? {}, parent: direction, from: { syntax: "inline", text: lastName(path), location } };
}

/** One item: nothing without a view, its only view, or all of its views in the layout that the
 * container gives them. */
function itemOf(views, span, { layout, direction, location, platform }) {
  const shown = [views ?? []].flat(Infinity);
  if (!shown.length) return [];
  const fact = spanOf(span, direction, { platform, location });
  const facts = fact ? [fact] : [];
  const [only] = shown;
  if (shown.length === 1 && !facts.length) return [only];
  if (shown.length === 1 && typeof only !== "string") return [{ ...only, facts: [...(only.facts ?? []), ...facts] }];
  return [{ type: "lazy item", declares: [["display", "flex"], ["direction", layout === "over" ? "overlay" : direction]], ...(facts.length ? { facts } : {}), children: shown }];
}

const resultOf = (value) => (value !== null && typeof value === "object" && Object.hasOwn(value, "result") ? value.result : undefined);

/** The children of a container with the items of such calls in their place. `rules.rows` are the
 * containers that go along a line. */
export function withLazyItems(rules, node, children, { nameOf, location }) {
  if (!rules) return children;
  const names = [node.type, ...(node.facts ?? []).map(({ path }) => path)].map(lastName);
  const direction = names.some((name) => rules.rows.includes(name)) ? "row" : "column";
  return children.flatMap((child) => {
    const rule = own(rules.calls, nameOf(child?.type, rules.calls));
    if (!rule) return [child];
    const { [rule.one ?? rule.each]: code, span } = child.arguments ?? {};
    const layout = { layout: rule.layout, direction, location: child.location ?? location, platform: rules.platform };
    if (rule.one && code !== undefined) return itemOf(code, resultOf(span) ?? span, layout);
    const results = resultOf(code);
    if (!Array.isArray(results)) return [{ type: child.type, location: child.location, unknown: `What the code of ${child.type} returns for its items is not known` }];
    const spans = resultOf(span);
    return results.flatMap((views, at) => itemOf(views, spans?.[at], layout));
  });
}
