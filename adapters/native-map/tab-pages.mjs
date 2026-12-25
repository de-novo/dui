// Pages with a bar of tabs: the entry of each page, the one that is chosen, and what stands
// around the bar. An iPad shows the entries in a sidebar instead, with a heading over each group.
import { isDeepStrictEqual } from "node:util";
import { tabItemNumbers } from "./bar-appearance.mjs";
import { holds } from "./rule-conditions.mjs";
import { areSwiped, dotsOf } from "./swiped-pages.mjs";
import { pagesInSidebar } from "./tab-customization.mjs";
import { asPinned, barAtTop } from "./top-tabs.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const arePages = (value) => Array.isArray(value) && value.every(isNode);
const put = (found, slot, items) => (found.slots[slot] ??= []).push(...items);
const without = (given, names) => Object.fromEntries(Object.entries(given).filter(([name]) => !names.includes(name)));

const ROW = "tab-sidebar-item";
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);

/** Whether a page is an entry with a page in it: of the class `type`, or one of the `same`. */
const isEntry = (page, { type, same = [] }) => page.type === type || same.includes(page.type);

/** A page that names its entry without the boxes that its modifiers made around it
 * (widget-changes.mjs), and the pages of a group likewise. `boxes` keeps, for each page, what
 * puts those boxes around another node. */
function unwrapped(page, rule, boxes) {
  if (page.type === "modified" && page.arguments?.[rule.entry] === undefined) {
    const [view, ...over] = page.children;
    const inner = unwrapped(view, rule, boxes);
    const around = boxes.get(inner);
    boxes.set(inner, (node) => ({ ...page, children: [around(node), ...over] }));
    return inner;
  }
  const children = rule.groups?.includes(page.type) ? own(page.arguments, rule.group) : undefined;
  const output = arePages(children) ? { ...page, arguments: { ...page.arguments, [rule.group]: children.map((one) => unwrapped(one, rule, boxes)) } } : page;
  boxes.set(output, (node) => node);
  return output;
}

/** The entry that a page gives itself: a node, a label, or the title and icon it has. */
function entryOf(page, rule) {
  const { type: pageType, arguments: given = {} } = page;
  const { entry, type, page: content = "content", group } = rule;
  const named = given[entry] ?? (isEntry(page, rule) ? undefined : given.title);
  if (isNode(named)) return named.type.endsWith("Label") ? { ...named, type } : named;
  if (named) return { type, arguments: { label: named } };
  if (!isEntry(page, rule)) return;
  return { type: pageType, arguments: without(given, [content, "value", group, "selectedChild"]) };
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
  // A page that is its own entry only names what it shows.
  if (isEntry(page, rule) && !own(given, entry)) return [given[content] ?? []].flat();
  return [{ ...page, arguments: without(given, [entry, "badge", ...by]) }];
}

// The page that is chosen: by its place, by a value it carries, or the page itself. A bar of
// tabs always shows one, so it starts with the first.
function chosenPage(pages, wanted, { by, stated }) {
  if (wanted === undefined) return stated ? Math.max(pages.findIndex(({ arguments: given }) => lastName(own(given, stated[0])) === stated[1]), 0) : 0;
  if (Number.isInteger(wanted) && !by.length) return wanted;
  const isWanted = (page) => isDeepStrictEqual(page, wanted) || by.some((name) => page.arguments?.[name] === wanted);
  return Math.max(pages.findIndex(isWanted), 0);
}

// A search tab stands apart from the others, in a circle of its own.
const isSearch = (page, { search }) => page.type === search?.type || holds({ when: search?.when ?? { role: "\0" } }, page.arguments ?? {});
const asSearch = (entry) => ({ ...entry, control: { kind: "tab-bar-item", variant: "search" } });

/** An entry of a bar that shows only the text of its pages: `bare` lists the arguments that
 * it leaves out, also those of a label with a text and an icon. */
function asText(entry, { bare = [] }) {
  if (!bare.length) return entry;
  const given = Object.entries(without(entry.arguments ?? {}, bare));
  const plain = given.map(([name, value]) => [name, isNode(value) && value.type.endsWith("Label") ? (value.arguments?._ ?? value.arguments?.title ?? value) : value]);
  return { ...entry, arguments: Object.fromEntries(plain) };
}

/** Which side of its page a bar stands on, and its size. Without tabs there is no bar. */
function sideOf({ sides, sized }, given) {
  const by = sides && [sides.by].flat().find((name) => given[name] !== undefined);
  const side = by && own(sides.of, lastName(given[by]));
  const size = sized && lastName(given[sized]);
  return { isHidden: side === null, look: { ...(side ? { variant: side } : {}), ...(size && size !== "regular" ? { size } : {}) } };
}

/** The bar with its entries, and the accessory above it. `itself` names the argument with what the
 * application gives the bar. What is shown over an entry goes with it. */
function bar(all, at, { rule, given, boxes, top }) {
  const pages = top?.pages ?? all;
  const named = pages.map((page) => tabOf(page, rule, page === all[at]));
  if (named.includes(undefined)) return;
  const shown = (entry, page) => (isEntry(page, rule) ? boxes.get(page)(entry) : entry);
  const placed = (entry, page) => (top?.isPinned(page) ? asPinned(entry) : entry);
  const entries = named.map((entry, index) => shown(placed(asText(entry, rule), pages[index]), pages[index]));
  const slots = {};
  const apart = pages.findIndex((page) => isSearch(page, rule));
  if (apart >= 0) slots.search = entries.splice(apart, 1).map(asSearch);
  const accessory = own(given, rule.accessory);
  if (accessory && given.isAccessoryEnabled !== false) slots.accessory = [accessory].flat();
  const numbers = { ...tabItemNumbers(own(given, rule.itself)?.arguments), ...top?.numbers };
  return { control: { kind: rule.bar ?? "tab-bar", ...sideOf(rule, given).look, ...(Object.keys(numbers).length ? { numbers } : {}) }, content: entries, slots };
}

const row = (entry, facts = {}) => ({ ...entry, control: { kind: ROW, ...facts } });
const childrenOf = ({ arguments: given = {} }, { group }) => own(given, group);

// What the application gave the row of this page in place of its title and icon.
function ownRow(page, { items = [] }) {
  const isFor = ({ arguments: given = {} }) => isDeepStrictEqual(given.content ?? given.request?.arguments?.content, page);
  return without(items.find(isFor)?.arguments ?? {}, ["request", "content"]);
}

/** The rows of the sidebar: one for each page, and a heading over the pages of a group. */
function rowsOf(pages, chosen, rule) {
  return pages.flatMap((page) => {
    const inner = rule.groups?.includes(page.type) ? childrenOf(page, rule) : undefined;
    if (inner && rule.sidebar.flat && holds({ when: rule.sidebar.flat }, page.arguments ?? {})) return rowsOf(inner, chosen, rule);
    if (inner) {
      const heading = { type: page.type, arguments: without(page.arguments, [rule.group, "selectedChild", "sidebarAppearance", "isSelected", "image"]) };
      return [row(heading, { variant: "section", state: ["expanded"] }), ...rowsOf(inner, chosen, rule)];
    }
    const { arguments: given = {}, ...entry } = tabOf(page, rule, false) ?? page;
    const instead = ownRow(page, rule);
    const kept = instead.contentConfiguration ? without(given, ["title", "image", "subtitle"]) : given;
    return [row({ ...entry, arguments: { ...kept, ...instead } }, page === chosen ? { state: ["selected"] } : {})];
  });
}

// What stands over, under and at the foot of the rows. A content configuration is read as a row.
function around(given, { parts }) {
  const read = (value) => (isNode(value) && value.type.endsWith("ContentConfiguration") ? row(value, { variant: "header" }) : { control: { kind: ROW, variant: "header" }, content: [value].flat() });
  const entries = Object.entries(parts).filter(([, name]) => own(given, name) != null);
  return Object.fromEntries(entries.map(([slot, name]) => [slot, slot === "bottom-bar" ? [given[name]].flat() : [read(given[name])]]));
}

const leaves = (pages, rule) => pages.flatMap((page) => (rule.groups?.includes(page.type) ? leaves(childrenOf(page, rule) ?? [], rule) : [page]));

/** The page the choice leads to: of a group, its chosen page or its first one. */
function shownPage(pages, given, rule) {
  const every = leaves(pages, rule);
  const wanted = own(given, rule.selected);
  const top = pages[chosenPage(pages, wanted, rule)];
  if (every.includes(top)) return every[chosenPage(every, wanted, rule)];
  const inner = leaves([top], rule);
  return inner[chosenPage(inner, own(top.arguments, "selectedChild"), rule)];
}

/** Pages with a bar of tabs, or with the sidebar that takes its place. */
export function tabs(found, wrapped, { rule, given }) {
  if (!arePages(wrapped)) return false;
  const boxes = new Map();
  const pages = wrapped.map((page) => unwrapped(page, rule, boxes));
  const inSidebar = rule.sidebar && holds(rule.sidebar, given);
  if (!inSidebar && pages.some(({ type }) => rule.split?.includes(type))) return false;
  const page = pages.length ? shownPage(pages, given, rule) : undefined;
  if (inSidebar) {
    const { variant, customized } = rule.sidebar;
    const listed = pagesInSidebar(pages, given, rule);
    if (!listed) found.unresolved.push(customized.by);
    put(found, "sidebar", [{ control: { kind: "tab-sidebar", ...(variant ? { variant } : {}) }, content: rowsOf(listed ?? pages, page, { ...rule, items: own(given, rule.sidebar.items) }), slots: around(given, rule.sidebar) }]);
  } else if (areSwiped(rule, given)) {
    const entries = pages.map((one) => ({ arguments: tabOf(one, rule, false)?.arguments ?? {} }));
    const dots = dotsOf(entries, chosenPage(pages, given[rule.selected], rule), rule, given);
    if (dots.length) put(found, "page-indicator", dots);
  } else if (!sideOf(rule, given).isHidden) {
    const top = barAtTop(pages, rule, given);
    const made = bar(pages, chosenPage(pages, given[rule.selected], rule), { rule, given, boxes, top });
    if (!made) return false;
    put(found, top ? "top-tabs" : "tab-bar", [made]);
  }
  if (!page) return;
  // What is shown over a view belongs to the page.
  const content = pageContent(page, rule);
  put(found, "content", isEntry(page, rule) ? content : content.map(boxes.get(page)));
}

/** A row of buttons apart from its pages: each one is of the class `buttons` and takes what its
 * page says, but for the arguments that are not about the button. */
export function buttons(found, pages, { rule, given }) {
  if (!arePages(pages)) return false;
  const at = chosenPage(pages, given[rule.selected], { by: [rule.by] });
  const buttonOf = (page, index) => ({ type: rule.buttons, arguments: { ...without(page.arguments ?? {}, rule.without), ...(index === at ? { isSelected: true } : {}) } });
  put(found, "content", pages.map(buttonOf));
}
