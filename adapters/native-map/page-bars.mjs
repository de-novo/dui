// A stack of pages names what stands in the bar above them: SwiftUI and UIKit write the title
// and the buttons on the page itself.
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const arePages = (value) => Array.isArray(value) && value.every(isNode);
const put = (found, slot, items) => (found.slots[slot] ??= []).push(...items);

// The bar of tools under the page, which the container hides unless it is told otherwise.
function toolsOf(page, { entries, type, hidden }, given) {
  const items = page.arguments?.[entries];
  return given[hidden] === false && items ? [{ type, arguments: { items } }] : [];
}

/** A stack of pages shows the last one, with its entry in the bar over it and its tools in
 * the bar under it. */
export function stack(found, pages, { rule, given }) {
  if (!arePages(pages) || !pages.length) return false;
  const page = pages.at(-1);
  const { [rule.stack]: entry, title } = page.arguments ?? {};
  const named = title === undefined ? {} : { title };
  put(found, "navigation-bar", [{ type: rule.type, ...entry, arguments: { ...named, ...entry?.arguments } }]);
  put(found, "content", [page]);
  const tools = rule.tools ? toolsOf(page, rule.tools, given) : [];
  if (tools.length) put(found, "tab-bar", tools);
}
