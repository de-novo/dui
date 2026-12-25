// The items of a window's bar, as AppKit arranges them on glass: neighbors that show only an
// icon share one piece, a text keeps its own, and an application can choose one item or make
// a group. A `$bar` rule of rules/input/content.v1.json says what a class holds; the AppKit
// reference host measured the arrangements (the cases navigation-bar-*).

import { belowInFullScreen, hidesToolbar } from "./full-screen-bars.mjs";
import { searchApart } from "./search-places.mjs";
import { UIKIT_BARS, isInBar } from "./uikit-bars.mjs";

const ITEM = "AppKit.NSToolbarItem";
const isText = (value) => typeof value === "string";
const isNode = (value) => !!value && typeof value === "object" && isText(value.type);
const lastName = (value) => (isText(value) ? value.split(".").at(-1) : value);
const given = (item) => item.arguments ?? {};
const nameOf = (item) => lastName(item.type);
const without = (values, name) => Object.fromEntries(Object.entries(values).filter(([key]) => key !== name));
const listOf = (value) => (value === undefined || value === null ? [] : [value].flat());

/** An item with what the bar decides about it; rules/input/content.v1.json has the names. */
const withRole = (item, toolbarRole, more = {}) => ({ ...item, arguments: { ...given(item), ...more, toolbarRole } });

const isItem = (item) => isNode(item) && nameOf(item) === "NSToolbarItem";
const isIcon = (item) => isItem(item) && given(item).image !== undefined && ["title", "label", "view", "badge", "style"].every((name) => given(item)[name] === undefined);

/** Neighbors that show only an icon stand on one piece of glass. */
function joined(items) {
  const runs = [];
  for (const item of items) {
    if (isIcon(item) && runs.at(-1)?.every(isIcon)) runs.at(-1).push(item);
    else runs.push([item]);
  }
  return runs.flatMap((run) => (run.length < 2 ? run : [{ control: { kind: "button-group", variant: "joined" }, content: run.map((item) => withRole(item, "joined")) }]));
}

/** What an item leaves out when the toolbar shows only icons, or only labels. */
const UNSEEN = { iconOnly: "label", labelOnly: "image" };

/** An item as its toolbar shows it: a room, or with the image or label that the mode leaves. */
function shown(item, displayMode) {
  if (isSpaceItem(item)) return spaceOf(SPACE_ITEMS[lastName(given(item).itemIdentifier)]);
  const unseen = UNSEEN[lastName(displayMode)];
  return unseen && isItem(item) ? { ...item, arguments: without(given(item), unseen) } : item;
}

/** The items of an `NSToolbar`. Its labels stand under the items unless it shows only one of both. */
function toolbar({ content = [], ...slots }, { displayMode, selectedItemIdentifier: chosen }) {
  const items = content.map((item) => shown(item, displayMode));
  if (chosen === undefined || chosen === null) return { slots: { ...slots, content: joined(items) } };
  const selected = items.map((item) => (isItem(item) ? withRole(item, "selectable", { isSelected: given(item).itemIdentifier === chosen }) : item));
  return { slots: { ...slots, content: selected } };
}

/** What an item with both a title and an icon shows, by the style of the window's labels. */
const LABELLED = { titleAndIcon: (title, image) => ({ ...image, label: title }), titleOnly: (title) => ({ label: title }) };

/** What SwiftUI makes of a view in a toolbar: a button becomes an item of the bar, which shows its
 * icon alone when it has one. */
function toolOf(view, labelStyle) {
  if (nameOf(view) !== "Button") return { type: ITEM, arguments: { view } };
  const { _: title, label, systemImage, ...rest } = given(view);
  const image = systemImage === undefined ? {} : { image: { type: "SwiftUICore.Image", arguments: { systemName: systemImage } } };
  const text = title ?? label;
  const shown = systemImage === undefined ? { title: text } : (LABELLED[labelStyle]?.(text, image) ?? image);
  return { ...view, type: ITEM, arguments: { ...rest, ...shown } };
}

/** The end of the bar that a placement names; the others are at the trailing one. */
const PLACES = { navigation: "leading", principal: "center" };

/** The room that SwiftUI leaves between two items. Items on both sides of it stand on glass of their own. */
const SPACES = { fixed: ["width", 0], flexible: ["grow", 1] };
const spaceOf = (sizing) => ({ type: "space", declares: [SPACES[lastName(sizing)] ?? SPACES.flexible] });
/** The same between the items of an `NSToolbar`, which are items with these names. */
const SPACE_ITEMS = { space: "fixed", flexibleSpace: "flexible" };
const isSpaceItem = (item) => isItem(item) && Object.hasOwn(SPACE_ITEMS, lastName(given(item).itemIdentifier));

/** The bar SwiftUI makes for a page: its tools at the end, after them the search field, and
 * under the bar the scopes of the search. */
function page({ trailing = [], leading = [], center = [], scopes = [], ...slots }, { tools, searchScope, toolbarLabelStyle, windowStyle, windowToolbarStyle, ...around }) {
  if (hidesToolbar(around)) return { slots: slots.content ? { content: slots.content } : {}, numbers: { frameless: 1 } };
  const ends = { leading: [...leading], center: [...center], trailing: [] };
  for (const tool of listOf(tools).filter(isInBar)) {
    const isHolder = ["ToolbarItem", "ToolbarItemGroup"].includes(nameOf(tool));
    const isSpace = nameOf(tool) === "ToolbarSpacer";
    const place = isHolder || isSpace ? PLACES[lastName(given(tool).placement)] : undefined;
    if (isSpace) {
      ends[place ?? "trailing"].push(spaceOf(given(tool)._));
      continue;
    }
    ends[place ?? "trailing"].push(...(isHolder ? listOf(given(tool).content) : [tool]).map((view) => toolOf(view, lastName(toolbarLabelStyle))));
  }
  const places = scopes.map((scope, index) => ({ type: ITEM, arguments: { title: scope, toolbarRole: "scope", isSelected: (scope.tag ?? given(scope).tag ?? index) === (searchScope ?? 0) } }));
  const search = searchApart(trailing, ["toolbar"]);
  const filled = { ...slots, leading: joined(ends.leading), center: [...ends.center, ...search.center.map((field) => ({ ...field, arguments: { ...given(field), isInMiddle: true } }))], trailing: [...joined(ends.trailing), ...search.others], scopes: places };
  const isUntitled = isNode(windowToolbarStyle) && given(windowToolbarStyle).showsTitle === false;
  if (isUntitled || lastName(windowStyle) === "hiddenTitleBar") [filled.title, filled.subtitle] = [[], []];
  return { slots: Object.fromEntries(Object.entries(filled).filter(([, items]) => items?.length)) };
}

const IN_BAR = new Set(["title", "subtitle", "toolbar", "below"]);

/** A toolbar can name items that stand before the title, and those in the middle of the window. The
 * bar of the window has a place for each. The items around the middle ones lean on them, as far as
 * the next flexible space. */
function arranged(slots) {
  const [bar, ...others] = listOf(slots.toolbar);
  if (!isNode(bar) || others.length) return slots;
  const { centeredItemIdentifiers: several, centeredItemIdentifier: one, items, ...values } = given(bar);
  const leading = listOf(items).filter((item) => isItem(item) && given(item).isNavigational === true);
  const rest = listOf(items).filter((item) => !leading.includes(item));
  const centered = new Set([...listOf(several), ...listOf(one)].map(lastName));
  const isCentered = (item) => isItem(item) && centered.has(lastName(given(item).itemIdentifier));
  const [first, last] = [rest.findIndex(isCentered), rest.findLastIndex(isCentered)];
  if (first < 0 && !leading.length) return slots;
  const isFlexible = (item) => isSpaceItem(item) && SPACE_ITEMS[lastName(given(item).itemIdentifier)] === "flexible";
  const after = rest.slice(last + 1);
  const free = after.findIndex(isFlexible);
  const places = first < 0 ? { leading, toolbar: rest } : { leading, preceding: rest.slice(0, first), center: rest.slice(first, last + 1), following: free < 0 ? after : after.slice(0, free), toolbar: free < 0 ? [] : after.slice(free + 1) };
  const apart = (some) => joined(some.map((item) => shown(isItem(item) ? { ...item, arguments: without(given(item), "isNavigational") } : item, values.displayMode)));
  const beside = Object.entries(places).filter(([place, some]) => place !== "toolbar" && some.length);
  return { ...slots, ...Object.fromEntries(beside.map(([place, some]) => [place, apart(some)])), toolbar: [{ ...bar, arguments: { ...values, items: places.toolbar } }] };
}

/** Views in the title bar of a window: at its end, or under it, which is the default. The view that
 * a toolbar keeps for a window that fills the screen stands there too, as the SDK says of the title
 * bar accessory that took its place, and all of them are cut while the menu bar is hidden. A window whose style does not name a title has no bar. */
function window({ accessory = [], ...slots }, { styleMask, isMenuBarVisible }) {
  const styles = styleMask === undefined ? undefined : listOf(styleMask).map(lastName);
  if (styles && !styles.includes("titled")) return { slots: Object.fromEntries(Object.entries(slots).filter(([name]) => !IN_BAR.has(name))) };
  const isBeside = (item) => ["trailing", "right"].includes(lastName(given(item).layoutAttribute));
  const [beside, under] = [accessory.filter(isBeside), accessory.filter((item) => !isBeside(item))];
  const below = styles?.includes("fullScreen") ? belowInFullScreen(under, listOf(slots.toolbar), isMenuBarVisible === true) : under;
  return { slots: { ...arranged(slots), ...(beside.length ? { accessory: beside } : {}), ...(below.length ? { below } : {}) } };
}

/** A group of items. One made of titles or images is a row of segments; one made of items
 * draws the items, on shared glass when they are icons. */
function group({ content = [], ...slots }, { titles, images, selectedIndex, controlRepresentation, selectionMode }) {
  const parts = titles ?? images;
  if (!parts) {
    const areIcons = content.length > 0 && content.every(isIcon);
    return { variant: areIcons ? "items" : "apart", slots: { ...slots, content: areIcons ? content.map((item) => withRole(item, "joined")) : content } };
  }
  const name = titles ? "title" : "image";
  const isChosen = (index) => index === selectedIndex && lastName(selectionMode) !== "momentary";
  const segments = parts.map((part, index) => ({ type: ITEM, arguments: { [name]: part, toolbarRole: "segment", ...(isChosen(index) ? { isSelected: true } : {}) } }));
  if (lastName(controlRepresentation) !== "collapsed") return { slots: { ...slots, content: segments } };
  return { variant: "collapsed", slots: { ...slots, content: [{ type: ITEM, arguments: without(given(segments[selectedIndex ?? 0]), "isSelected") }] } };
}

const BARS = { toolbar, page, window, group, ...UIKIT_BARS };

/** The slots of a bar as the platform fills them, and the variant and the numbers it makes of
 * the control. The bars of iOS are in uikit-bars.mjs. */
export const barSlots = (filled, kind, values) => BARS[kind](filled, values);
