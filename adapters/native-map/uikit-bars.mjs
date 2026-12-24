// The items of a navigation bar and a toolbar, as iOS 26 arranges them on glass. A `$bar` rule
// of rules/input/content.v1.json says what a class holds; the UIKit reference host measured the
// arrangements. UIKit gives neighbors that show a picture one piece of glass and each text its
// own; SwiftUI puts all neighbors on one piece until a spacer or a prominent button.
import { appearancesOf, barGround, stretchedPicture, tabItemNumbers } from "./bar-appearance.mjs";
import { beside } from "./overlays.mjs";
import { searchApart } from "./search-places.mjs";

const ITEM = "UIKit.UIBarButtonItem";
const isText = (value) => typeof value === "string";
const isNode = (value) => !!value && typeof value === "object" && isText(value.type);
const lastName = (value) => (isText(value) ? value.split(".").at(-1) : value);
const given = (item) => item.arguments ?? {};
const nameOf = (item) => lastName(item.type);
const listOf = (value) => (value === undefined || value === null ? [] : [value].flat());
const withValues = (item, values) => ({ ...item, arguments: { ...given(item), ...values } });
const named = (values) => Object.fromEntries(Object.entries(values).filter(([, value]) => value !== undefined));

// --- Items ---

const SPACES = { flexibleSpace: true, fixedSpace: true };
const systemName = (item) => lastName(given(item).systemItem ?? given(item).barButtonSystemItem);
/** `flexibleSpace` or `fixedSpace`, whether made by its own function or as a system item. */
const spaceOf = (item) => [nameOf(item), systemName(item)].find((name) => SPACES[name]);
const isProminent = (item) => ["prominent", "done"].includes(lastName(given(item).style)) || systemName(item) === "done";
const WORDS = new Set(["edit", "save"]);

/** Whether an item shares its glass with a neighbor that shows a picture too. */
function isPicture(item) {
  const { image, customView, sharesBackground, hidesSharedBackground } = given(item);
  if (isProminent(item) || hidesSharedBackground === true || sharesBackground === false) return false;
  const system = systemName(item);
  return system ? system !== "close" && !WORDS.has(system) : image !== undefined || customView !== undefined;
}

const onGlass = (items) => ({ control: { kind: "button-group", variant: "bar" }, content: items.map((item) => withValues(item, { toolbarRole: "shared" })) });

/** An item with the image behind it as a view of its own size: that of the item, or `common`. */
function onImage(item, common) {
  if (Array.isArray(item)) return item.map((one) => onImage(one, common));
  const image = given(item).backgroundImage ?? (item.type === ITEM ? common : undefined);
  return image ? withValues(item, { backgroundImage: { type: "UIKit.UIImageView", arguments: { image } } }) : item;
}

/** The items with each run of neighbors that `shares` on one piece of glass. A list inside
 * the items is a group that has its own. */
function joined(items, shares) {
  const runs = [];
  for (const item of items) {
    if (!Array.isArray(item) && shares(item) && runs.at(-1)?.open) runs.at(-1).items.push(item);
    else runs.push({ items: [item].flat(), open: !Array.isArray(item) && shares(item) });
  }
  return runs.map(({ items: run }) => (run.length < 2 ? run[0] : onGlass(run)));
}

/** The members of a group of items; a group of one is that item. */
function membersOf(group) {
  const members = nameOf(group) === "UIBarButtonItemGroup" ? listOf(given(group).barButtonItems) : [group];
  return members.length < 2 ? members : [members];
}

// --- UIKit ---

/** The items with the room that spaces between them leave. A space parts the glass and pushes
 * what comes after it. */
function spaced(items) {
  const placed = [];
  let room = 0;
  for (const item of items) {
    const space = item.type && spaceOf(item);
    if (space === "fixedSpace") room += given(item)._ ?? given(item).width ?? 0;
    else if (space) placed.push({ type: "space", declares: [["grow", 1]] });
    else placed.push(room ? { type: "space", declares: [["marginStart", room]], children: [item] } : item);
    if (!space) room = 0;
  }
  return placed;
}

/** What the item before gives the button that goes back to it. `arrow` is the picture that the bar
 * has in place of its arrow, beside a title. */
function backTo(previous, arrow) {
  const { title, image, backgroundImage, backgroundOffset } = previous ? given(given(previous).backBarButtonItem ?? {}) : {};
  const behind = backgroundImage && stretchedPicture(backgroundImage, backgroundOffset);
  const [label, icon] = [title && !image ? [title] : undefined, image ?? arrow];
  return { control: { kind: "back-button" }, content: [], slots: named({ label, icon: icon && [icon], background: behind && [behind] }) };
}

/** The back button of an item, unless its own items stand in its place. */
function backButton({ backAction, hidesBackButton, leftItemsSupplementBackButton, previousItem }, leading, arrow) {
  if (hidesBackButton === true || (leading.length && leftItemsSupplementBackButton !== true)) return [];
  if (!backAction && previousItem === undefined) return [];
  const title = isNode(backAction) && previousItem === undefined ? given(backAction).title : undefined;
  return [title ? { control: { kind: "back-button" }, slots: { label: [title] } } : backTo(previousItem, arrow)];
}

// The arguments that fill one side of the bar. They have one store, so the last one counts.
const lastGiven = (values, names) => Object.keys(values).filter((name) => names.includes(name) && values[name] !== null).at(-1);

function sideOf(values, items, groups) {
  const name = lastGiven(values, [...items, groups]);
  const list = listOf(values[name]);
  return { list: list.flatMap(membersOf), isGroups: name === groups };
}

/** A `UINavigationItem`: the items at both ends, the back button and, under a large title,
 * the texts that take the place of the others. */
function navigationItem(slots, values) {
  const left = sideOf(values, ["leftBarButtonItem", "leftBarButtonItems"], "leadingItemGroups");
  const right = sideOf(values, ["rightBarButtonItem", "rightBarButtonItems"], "trailingItemGroups");
  // UIKit counts the right items from the edge of the bar inward.
  const trailing = [...(right.isGroups ? right.list : right.list.toReversed()), ...listOf(values.pinnedTrailingGroup).flatMap(membersOf)];
  const ground = barGround(values);
  const dressed = (items) => items.map((item) => onImage(item, ground.behindButtons));
  const ends = {
    leading: [...backButton(values, left.list, ground.arrow), ...spaced(joined(dressed(left.list), isPicture))],
    trailing: spaced(joined(dressed(trailing), isPicture)),
    center: listOf(values.centerItemGroups).flatMap(membersOf).map((one) => (Array.isArray(one) ? onGlass(one) : one)),
  };
  const large = values.largeVariant;
  const texts = large ? { title: values.largeTitle, subtitle: values.largeSubtitleView ?? values.largeAttributedSubtitle ?? values.largeSubtitle } : {};
  for (const [name, text] of Object.entries(texts)) if (text !== undefined && text !== null) ends[name] = [text];
  const filled = { ...slots, ...ground.slots, ...ends };
  return { variant: large, numbers: ground.numbers, unread: ground.unread, slots: Object.fromEntries(Object.entries(filled).filter(([, items]) => items.length)) };
}

// Where a large title stands: under the buttons, or in their row.
const LARGE = { always: "large", never: undefined, inline: "inline-large" };

/** How the last item draws a large title: an automatic one follows the item before it. */
function largeVariant(items, prefers) {
  if (prefers !== true) return;
  const modes = items.map((item) => lastName(given(item).largeTitleDisplayMode)).filter((mode) => Object.hasOwn(LARGE, mode));
  return LARGE[modes.at(-1) ?? "always"];
}

/** The item that shows of a stack, with what the ones under it decide. */
export function topItem(items, bar = {}) {
  const large = largeVariant(items, bar.prefersLargeTitles);
  const appearances = { ...appearancesOf(bar), ...appearancesOf(given(items.at(-1))) };
  const more = { ...appearances, ...(items.length > 1 ? { previousItem: items.at(-2) } : {}), ...(large ? { largeVariant: large } : {}) };
  return Object.keys(more).length ? withValues(items.at(-1), more) : items.at(-1);
}

/** A `UINavigationBar` shows the last of its items. */
function navigationBar({ content = [], ...slots }, values) {
  return { slots: content.length ? { ...slots, content: [topItem(content, values)] } : slots };
}

/** A `UITabBar` with the style of its items. */
const tabBar = (slots, values) => ({ slots, numbers: tabItemNumbers(values) });

/** The items of a `UIToolbar`. */
function tools({ content = [], ...slots }) {
  return { slots: { ...slots, content: spaced(joined(content.map((item) => onImage(item)), (item) => !spaceOf(item) && isPicture(item))) } };
}

// --- SwiftUI ---

const isEdited = ({ editMode = "inactive" }) => lastName(editMode) !== "inactive";

/** What SwiftUI makes of a view in a toolbar: a button or a menu becomes an item of the bar,
 * which shows its icon alone when it has one. */
function toolOf(view, placement, around) {
  if (nameOf(view) === "EditButton") return { type: ITEM, arguments: { systemItem: isEdited({ ...around, ...view.environment, ...given(view) }) ? "done" : "edit" } };
  if (!["Button", "Menu"].includes(nameOf(view))) return { type: ITEM, arguments: { customView: view } };
  const { _: title, label, systemImage, image, role, buttonStyle, tint, disabled, badge } = given(view);
  const symbol = systemImage === undefined ? image : { type: "SwiftUICore.Image", arguments: { systemName: systemImage } };
  const [text, sort] = [title ?? label, lastName(role)];
  // A button of a role without a label shows the icon of the role.
  const usual = text === undefined && symbol === undefined ? { confirm: "done", cancel: "close", close: "close" }[sort] : undefined;
  const isStrong = ["borderedProminent", "glassProminent"].includes(lastName(buttonStyle));
  const values = named({ title: symbol ? undefined : text, image: symbol, systemItem: usual, style: isStrong ? "prominent" : undefined, tint, disabled, badge });
  const isBold = placement === "confirmationAction" && !symbol;
  return { type: ITEM, arguments: values, ...(isBold ? { declares: [["fontWeight", 600]] } : {}) };
}

// Where a placement puts its items: the end of the bar, and their turn there.
const ENDS = {
  topBarLeading: ["leading", 0], navigationBarLeading: ["leading", 0], navigation: ["leading", 0], cancellationAction: ["leading", 1],
  automatic: ["trailing", 0], topBarTrailing: ["trailing", 1], navigationBarTrailing: ["trailing", 1], destructiveAction: ["trailing", 1],
  primaryAction: ["trailing", 2], confirmationAction: ["trailing", 2], secondaryAction: ["trailing", 3],
  bottomBar: ["bottom", 0], status: ["status", 0],
  principal: ["title", 0], title: ["title", 0], subtitle: ["subtitle", 0], largeTitle: ["largeTitle", 0], largeSubtitle: ["largeSubtitle", 0],
};
const MORE = { type: ITEM, arguments: { image: { type: "SwiftUICore.Image", arguments: { systemName: "ellipsis" } } } };
const TEXTS = ["title", "subtitle", "largeTitle", "largeSubtitle"];

/** Whether an entry of a toolbar shows: `hidden(true)` takes it away. */
export const isInBar = (entry) => given(entry).isHidden !== true;

/** One entry of a toolbar as items with their place, or a space between two items. */
function entriesOf(entry, around) {
  const name = nameOf(entry);
  const isHolder = ["ToolbarItem", "ToolbarItemGroup", "ToolbarSpacer"].includes(name);
  const placement = isHolder ? (lastName(given(entry).placement) ?? "automatic") : "automatic";
  const [place, turn] = ENDS[placement] ?? [];
  if (name === "ToolbarSpacer") return [{ place, turn, space: lastName(given(entry)._ ?? "flexible") }];
  if (name === "ToolbarTitleMenu") return [{ place: "menu" }];
  if (placement === "secondaryAction") return [{ place, turn, item: MORE, isMore: true }];
  const views = isHolder ? listOf(given(entry).content) : [entry];
  const isBare = lastName(given(entry).sharedBackgroundVisibility) === "hidden";
  return views.map((view) => ({ place, turn, item: TEXTS.includes(place) ? view : withValues(toolOf(view, placement, around), isBare ? { hidesSharedBackground: true } : {}) }));
}

const isShared = (item) => !isProminent(item) && systemName(item) !== "close" && given(item).hidesSharedBackground !== true;

/** The items of one end in the order of their turns, on glass. */
function endOf(entries, place) {
  const mine = entries.filter((one) => one.place === place).toSorted((a, b) => a.turn - b.turn);
  const once = mine.filter((one, index) => !one.isMore || mine.findIndex(({ isMore }) => isMore) === index);
  const items = joined(once.map(({ item, space }) => item ?? { type: space === "fixed" ? "fixedSpace" : "flexibleSpace" }), (item) => !spaceOf(item) && isShared(item));
  return items;
}
const withoutSpaces = (items) => items.filter((item) => !item.type || !spaceOf(item));

/** The bar under the page. A status stands in its middle, between the other items. */
function bottomBar(entries) {
  const [items, status] = [endOf(entries, "bottom"), endOf(entries, "status")];
  if (!items.length && !status.length) return;
  const flexible = { type: "UIKit.UIBarButtonItem.flexibleSpace", arguments: {} };
  const spaced = items.map((item) => (item.type && spaceOf(item) === "flexibleSpace" ? flexible : item));
  const [first, ...others] = spaced;
  const content = status.length && first ? [first, flexible, ...status, flexible, ...others] : [...spaced, ...status];
  return { type: "UIKit.UIToolbar", arguments: { items: content } };
}

/** The bar SwiftUI makes for a page from its toolbar. */
function screen({ leading = [], trailing = [], content: shown = [], ...slots }, { tools: toolbar, displayMode, editMode, barVisibility, visibleBar }) {
  const { center, others: content } = searchApart(shown);
  const entries = listOf(toolbar).filter((entry) => isNode(entry) && isInBar(entry)).flatMap((entry) => entriesOf(entry, { editMode }));
  const textAt = (place) => entries.filter((one) => one.place === place).slice(0, 1).map(({ item }) => item);
  const isInline = lastName(displayMode) === "inline";
  const texts = { title: textAt(isInline ? "title" : "largeTitle"), subtitle: textAt(isInline ? "subtitle" : "largeSubtitle") };
  const isHidden = lastName(barVisibility) === "hidden" && listOf(visibleBar).some((one) => lastName(one) === "bottomBar");
  const bottom = isHidden ? undefined : bottomBar(entries);
  const page = bottom && content.length ? [beside(content.length > 1 ? { type: "page", children: content } : content[0], [bottom], { edge: "bottom", alignment: "fill", gap: 0 })] : content;
  const filled = {
    ...slots,
    ...Object.fromEntries(Object.entries(texts).filter(([, items]) => items.length)),
    // A large title stands under the bar, whose middle then shows the principal item.
    center: [...(isInline ? [] : textAt("title")), ...center],
    leading: [...leading, ...withoutSpaces(endOf(entries, "leading"))],
    trailing: [...withoutSpaces(endOf(entries, "trailing")), ...trailing],
    content: page,
  };
  return { numbers: entries.some(({ place }) => place === "menu") ? { menu: 1 } : {}, slots: Object.fromEntries(Object.entries(filled).filter(([, items]) => items.length)) };
}

// --- Control groups ---

/** A button as a segment, which shows its icon alone when it has one. */
function segmentOf(view) {
  if (nameOf(view) !== "Button") return view;
  const { _: title, label, systemImage, image, disabled } = given(view);
  const icon = systemImage === undefined ? image : { type: "SwiftUICore.Image", arguments: { systemName: systemImage } };
  const slots = icon ? { icon: [icon] } : { label: listOf(title ?? label) };
  return { type: view.type, control: { kind: "segment", ...(disabled === true ? { numbers: { off: 1 } } : {}) }, slots };
}

/** The same on macOS, where the buttons are segments in each style that shows them, and a menu
 * shows its name only. */
function segmentGroup({ content = [], label, ...slots }, { controlGroupStyle }) {
  const isMenu = !["automatic", "navigation"].includes(lastName(controlGroupStyle) ?? "automatic");
  return { slots: isMenu ? { ...slots, ...(label ? { label } : {}) } : { ...slots, content: content.map(segmentOf) } };
}

/** What a `ControlGroup` makes of its buttons: segments of which none is chosen, or the rows of a
 * menu. Those that stand apart stay buttons. */
function controlGroup({ content = [], ...slots }, { controlGroupStyle }) {
  const style = lastName(controlGroupStyle) ?? "automatic";
  if (style === "navigation") return { slots: { ...slots, content } };
  if (style !== "automatic") return { slots: { ...slots, menu: content } };
  const { label: _unseen, ...shown } = slots;
  return { slots: { ...shown, content: content.map(segmentOf) } };
}

/** The line over the browser of documents: at its end the items of the application stand on the
 * glass of the browser's own buttons. */
function files({ leading = [], trailing = [], ...slots }) {
  const ends = { leading: spaced(joined(leading.flatMap(membersOf), isPicture)), trailing: trailing.map((item) => withValues(item, { toolbarRole: "shared" })) };
  return { slots: { ...slots, ...Object.fromEntries(Object.entries(ends).filter(([, items]) => items.length)) } };
}

export const UIKIT_BARS = { controlGroup, segmentGroup, navigationItem, navigationBar, tabBar, tools, screen, files };
