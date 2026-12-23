// Pages that name what stands in the bar around them: the entries of a bar of tabs, and the
// title and buttons of a navigation bar. SwiftUI and UIKit write both on the page itself.
import { isDeepStrictEqual } from "node:util";

const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const arePages = (value) => Array.isArray(value) && value.every(isNode);
const put = (found, slot, items) => (found.slots[slot] ??= []).push(...items);

const without = (given, names) => Object.fromEntries(Object.entries(given).filter(([name]) => !names.includes(name)));

/** The entry that a page gives itself: a node, a label, or the title and icon it has. */
function entryOf({ type: pageType, arguments: given = {} }, { entry, type }) {
  const named = given[entry] ?? (pageType === type ? undefined : given.title);
  if (isNode(named)) return named.type.endsWith("Label") ? { ...named, type } : named;
  if (named) return { type, arguments: { label: named } };
  if (pageType !== type) return;
  return { type, arguments: without(given, ["content", "value"]) };
}

function tabOf(page, rule, isSelected) {
  const entry = entryOf(page, rule);
  if (!entry) return;
  const badge = page.arguments?.badge;
  const more = { ...(badge === undefined ? {} : { badge }), ...(isSelected ? { isSelected } : {}) };
  return { ...entry, arguments: { ...entry.arguments, ...more } };
}

/** What the page itself shows: all of it without what it says for the bar, or its content. */
function pageContent(page, { entry, by, page: content = "content" }) {
  const given = page.arguments ?? {};
  if (entry !== undefined && !given[entry]) return [given[content] ?? []].flat();
  return [{ ...page, arguments: without(given, [entry, "badge", ...by]) }];
}

// The page that is chosen: by its place, by a value it carries, or the page itself. A bar of
// tabs always shows one, so it starts with the first.
function chosenPage(pages, wanted, by) {
  if (wanted === undefined) return 0;
  if (Number.isInteger(wanted) && !by.length) return wanted;
  const isWanted = (page) => isDeepStrictEqual(page, wanted) || by.some((name) => page.arguments?.[name] === wanted);
  return Math.max(pages.findIndex(isWanted), 0);
}

/** Pages with a bar of tabs: the entry of each page, and the page that is chosen. */
export function tabs(found, pages, { rule, given }) {
  if (!arePages(pages)) return false;
  const at = chosenPage(pages, given[rule.selected], rule.by);
  const entries = pages.map((page, index) => tabOf(page, rule, index === at));
  if (entries.includes(undefined)) return false;
  put(found, "tab-bar", [{ control: { kind: "tab-bar" }, content: entries }]);
  if (pages[at]) put(found, "content", pageContent(pages[at], rule));
}

/** A stack of pages shows the last one, with its entry in the bar. */
export function stack(found, pages, { rule }) {
  if (!arePages(pages) || !pages.length) return false;
  const page = pages.at(-1);
  const { [rule.stack]: entry, title } = page.arguments ?? {};
  const named = title === undefined ? {} : { title };
  put(found, "navigation-bar", [{ type: rule.type, ...entry, arguments: { ...named, ...entry?.arguments } }]);
  put(found, "content", [page]);
}
