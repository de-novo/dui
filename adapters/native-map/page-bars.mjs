// A stack of pages names what stands in the bar above them: SwiftUI and UIKit write the title
// and the buttons on the page itself.
import { holds } from "./rule-conditions.mjs";
import { topItem } from "./uikit-bars.mjs";

const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const arePages = (value) => Array.isArray(value) && value.every(isNode);
const put = (found, slot, items) => (found.slots[slot] ??= []).push(...items);

// The bar of tools under the page, which the container hides unless it is told otherwise.
function toolsOf(page, { entries, type, hidden }, given) {
  const items = page.arguments?.[entries];
  return given[hidden] === false && items ? [{ type, arguments: { items } }] : [];
}

// The entry of a page in the bar, with the title of the page when it has none of its own.
function entryOf(page, rule) {
  const { [rule.stack]: entry, title } = page.arguments ?? {};
  return { type: rule.type, ...entry, arguments: { ...(title === undefined ? {} : { title }), ...entry?.arguments } };
}

/** A stack of pages shows the last one, with its entry in the bar over it and its tools in
 * the bar under it. `bare` says when it shows the page without its bars. */
export function stack(found, pages, { rule, given }) {
  if (!arePages(pages) || !pages.length) return false;
  const page = pages.at(-1);
  if (rule.bare && holds({ when: rule.bare }, given)) {
    put(found, "content", [page]);
    return;
  }
  put(found, "navigation-bar", [topItem(pages.map((one) => entryOf(one, rule)), given.navigationBar?.arguments)]);
  put(found, "content", [page]);
  const tools = rule.tools ? toolsOf(page, rule.tools, given) : [];
  if (tools.length) put(found, "tab-bar", tools);
}
