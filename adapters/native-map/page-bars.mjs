// Pages that name what stands in the bar around them: the entries of a bar of tabs, and the
// title and buttons of a navigation bar. SwiftUI and UIKit write both on the page itself.
import { isDeepStrictEqual } from "node:util";

const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const arePages = (value) => Array.isArray(value) && value.every(isNode);
const put = (found, slot, items) => (found.slots[slot] ??= []).push(...items);

const without = (given, names) => Object.fromEntries(Object.entries(given).filter(([name]) => !names.includes(name)));

/** The page that names its entry, inside the boxes that its modifiers made around it
 * (widget-changes.mjs), and `around`, which puts those boxes around another node. */
function unwrapped(page, rule) {
  if (page.type !== "modified" || page.arguments?.[rule.entry] !== undefined) return { page, around: (node) => node };
  const [view, ...over] = page.children;
  const inner = unwrapped(view, rule);
  return { page: inner.page, around: (node) => ({ ...page, children: [inner.around(node), ...over] }) };
}

/** Whether a page is an entry with a page in it: of the class `type`, or one of its `kinds`. */
const isEntry = ({ type }, rule) => [rule.type, ...(rule.kinds ?? [])].includes(type);

/** The entry that a page gives itself: a node, a label, or the title and icon it has. */
function entryOf(page, rule) {
  const { entry, type, page: content = "content" } = rule;
  const given = page.arguments ?? {};
  const named = given[entry] ?? (isEntry(page, rule) ? undefined : given.title);
  if (isNode(named)) return named.type.endsWith("Label") ? { ...named, type } : named;
  if (named) return { type, arguments: { label: named } };
  if (!isEntry(page, rule)) return;
  return { type: page.type, arguments: without(given, [content, "value"]) };
}

function tabOf(page, rule, isSelected) {
  const entry = entryOf(page, rule);
  if (!entry) return;
  const badge = page.arguments?.badge;
  const more = { ...(badge === undefined ? {} : { badge }), ...(isSelected ? { isSelected } : {}) };
  return { ...entry, arguments: { ...entry.arguments, ...more } };
}

/** What the page itself shows: all of it without what it says for the bar, or its content. */
function pageContent(page, rule) {
  const { entry, by, page: content = "content" } = rule;
  const given = page.arguments ?? {};
  if (isEntry(page, rule) && !given[entry]) return [given[content] ?? []].flat();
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
  const inner = pages.map((page) => unwrapped(page, rule));
  const at = chosenPage(inner.map(({ page }) => page), given[rule.selected], rule.by);
  const entries = inner.map(({ page }, index) => tabOf(page, rule, index === at));
  if (entries.includes(undefined)) return false;
  // What is shown over a tab belongs to its entry, and what is shown over a view to the page.
  const shown = entries.map((entry, index) => (isEntry(inner[index].page, rule) ? inner[index].around(entry) : entry));
  put(found, "tab-bar", [{ control: { kind: rule.bar ?? "tab-bar" }, content: shown }]);
  const chosen = inner[at];
  if (!chosen) return;
  const content = pageContent(chosen.page, rule);
  put(found, "content", isEntry(chosen.page, rule) ? content : content.map(chosen.around));
}

/** A row of buttons apart from its pages: each one is of the class `buttons` and takes what its
 * page says, but for the arguments that are not about the button. */
export function buttons(found, pages, { rule, given }) {
  if (!arePages(pages)) return false;
  const at = chosenPage(pages, given[rule.selected], [rule.by]);
  const buttonOf = (page, index) => ({ type: rule.buttons, arguments: { ...without(page.arguments ?? {}, rule.without), ...(index === at ? { isSelected: true } : {}) } });
  put(found, "content", pages.map(buttonOf));
}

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
