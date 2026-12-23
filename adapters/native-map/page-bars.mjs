// A stack of pages names what stands in the bar above them: SwiftUI and UIKit write the title
// and the buttons on the page itself.
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const arePages = (value) => Array.isArray(value) && value.every(isNode);
const put = (found, slot, items) => (found.slots[slot] ??= []).push(...items);

/** A stack of pages shows the last one, with its entry in the bar. */
export function stack(found, pages, { rule }) {
  if (!arePages(pages) || !pages.length) return false;
  const page = pages.at(-1);
  const { [rule.stack]: entry, title } = page.arguments ?? {};
  const named = title === undefined ? {} : { title };
  put(found, "navigation-bar", [{ type: rule.type, ...entry, arguments: { ...named, ...entry?.arguments } }]);
  put(found, "content", [page]);
}
