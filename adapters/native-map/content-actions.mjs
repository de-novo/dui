// What each kind of rule in rules/input/content.v1.json does with the value of an argument.
import { appearance } from "./appearance.mjs";
import { plan } from "./control-resolution.mjs";
import { column, panes, selects, selectsTexts, groundActions } from "./tree.mts";
import { meshView, partImageActions, particles } from "./drawing.mts";
import { isDeepStrictEqual } from "node:util";
import { attachedImageActions } from "./attached-images.mjs";
import { acceleratorKeys, acceleratorOf, keySigns } from "./accelerators.mjs";
import { annotatedTextActions } from "./annotated-texts.mjs";
import { flutterActions } from "./flutter.mts";
import { browse } from "./browser-columns.mjs";
import { accessories } from "./cell-accessories.mjs";
import { calendarParts, isCalendarValue } from "./calendar-values.mjs";
import { preparedActions } from "./prepared-widgets.mjs";
import { contentValue } from "./content-values.mts";
import { iconSymbol } from "./icon-names.mjs";
import { grid } from "./cell-grids.mjs";
import { stack } from "./page-bars.mjs";
import { cellPulseActions } from "./cell-pulses.mjs";
import { gtkAboutActions } from "./gtk-about.mjs";
import { gtkAppsActions } from "./gtk-apps.mjs";
import { paletteActions } from "./menu-palettes.mjs";
import { gtkCellActions } from "./gtk-cells.mjs";
import { gtkFontsActions } from "./gtk-fonts.mjs";
import { pagedRowsActions } from "./paged-rows.mjs";
import { pangoMarkup } from "./pango-markup.mjs";
import { pagePictureActions } from "./page-pictures.mjs";
import { plainButtonActions } from "./plain-buttons.mjs";
import { sharedItems } from "./shared-items.mjs";
import { card, sharePreview } from "./share-previews.mjs";
import { sheetActions } from "./sheet-detents.mjs";
import { outline } from "./snapshot-rows.mjs";
import { collectionActions } from "./collection-grids.mjs";
import { edgeActions } from "./edge-rooms.mjs";
import { sizingActions, maskActions, hiddenTextActions } from "./widgets.mts";
import { stripActions } from "./strip-items.mjs";
import { buttons, tabs } from "./tab-pages.mjs";
import { columns, rows, table } from "./tables.mts";
import { decorations } from "./window-decorations.mjs";
import { shortcutText } from "./flutter-shortcuts.mjs";
import { gtkShortcutsActions } from "./gtk-shortcuts.mjs";
import { hosted, windowTabs } from "./window-tabs.mjs";
import { movedContentActions } from "./moved-content.mjs";
import { pagingActions } from "./paging-view.mjs";
import { sceneWindowActions } from "./scene-windows.mjs";
import { scrollViewActions } from "./scroll-views.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isText = (value) => typeof value === "string";
const isNode = (value) => !!value && typeof value === "object" && isText(value.type);
const put = (found, slot, items) => (found.slots[slot] ??= []).push(...items);

// The value of a rule for this class: arguments that change how a name reads.
const optionsOf = (rule, given) =>
  Object.fromEntries(Object.entries(rule.options ?? {}).map(([option, argument]) => [option, given[argument]]));

const text = (value) => (typeof value === "number" ? String(value) : value);

function firstPicture(found, value, context) {
  const items = (Array.isArray(value) ? value : [value]).map(text);
  const first = appearance("content", { action: "first", items: items.map((item) => ({
    null: item === null, text: isText(item) ? item : undefined, node: isNode(item), control: !!item?.control,
  })) });
  return first === undefined ? false : ACTIONS.image(found, items[first], context);
}

// A part of a control that the platform makes itself, such as one segment. `controlTree`
// gives it the look of the control around it. `part` is its kind, or its kind and variant.
export const partOf = (item, part, state = []) => ({ control: { ...(isText(part) ? { kind: part } : part), ...(state.length ? { state } : {}) }, content: [item] });

// The item that carries a value of the application: a part made for it, such as a segment, holds it.
const carrierOf = (item) => (item.control && item.content?.length === 1 ? item.content[0] : item);

/** What each rule does with a value. An action adds to `found` and answers `false` for a value
 * it does not understand. `read` reads the content of a widget inside the value. */
export const ACTIONS = {
  accessories,
  tabs,
  stack,
  column,
  buttons,
  table,
  columns,
  panes,
  outline,
  selects,
  selectsTexts,
  grid,
  windowTabs,
  hosted,
  browse,
  sharedItems,
  sharePreview,
  card,
  // Child widgets, or a text written as one.
  children: contentValue("children"),
  // What code of the app makes of the content, which shows in its place.
  replaces: contentValue("replaces"),
  // A text whose lines the widget may run together, with a sign where each of them ended.
  paragraph: contentValue("paragraph"),
  // Content over the screen or next to the widget, in a control of its own when `draws` says so.
  overlay: contentValue("overlay"),
  // A view that fills the widget behind all that it shows.
  // Where the content of a slot stands in the room of the slot.
  standsIn: contentValue("standsIn"),
  behind: contentValue("behind"),
  // A bar that takes room from what the widget shows, at the edge that another argument names.
  barAt: contentValue("barAt"),
  // Several children in one object, such as a list delegate.
  inline(found, value, { platform, read }) {
    if (!isNode(value)) return ACTIONS.children(found, value);
    const inner = read({ platform, ...value });
    // Only children move over: an object that holds anything else is not such a list.
    if (!appearance("content", { action: "inline", slots: !!Object.keys(inner.slots).length,
      rest: !!Object.keys(inner.rest).length, unresolved: !!inner.unresolved.length, picture: !!(inner.symbol || inner.image) })) return false;
    found.children.push(...inner.children);
  },
  // A class that shows every picture as an icon (`asIcon`) has a size of its own for it.
  image(found, value, { platform, rule, read }) {
    if (isNode(value)) {
      const inner = read({ platform, ...value });
      const picture = !!(inner.image || inner.symbol);
      const styles = appearance("content", { action: "image", picture,
        icon: picture && !!rule.asIcon, properties: picture ? inner.style.map(([property]) => property) : [] });
      if (!styles) return false;
      Object.assign(found, { image: inner.image, symbol: inner.symbol });
      found.style.push(...styles.map((i) => inner.style[i]));
      found.unresolved.push(...inner.unresolved);
    } else {
      if (!isText(value) || !value) return false;
      found.image = value;
    }
  },
  // The first picture of a sequence, which shows while the sequence has not begun.
  firstPicture,
  symbol(found, value, { platform, rule, given, apple, read }) {
    if (isNode(value)) return ACTIONS.image(found, value, { platform, rule, read });
    // `Icons.adaptive` has two icons for a name: `apple` says the app runs on iOS or macOS.
    const icon = iconSymbol(rule.symbol, value, { ...optionsOf(rule, given), apple });
    if (!icon) return false;
    found.symbol = icon.symbol;
    if (icon.mirrored) found.style.push(["contentMirroring", "rtl"]);
  },
  glyph: contentValue("glyph"),
  // The one child that shows, by its place.
  pick: contentValue("pick"),
  // A number of a style property. `none` is the one that sets nothing.
  number: contentValue("number"),
  // A named value of a style property. Its names can mean something else while the argument
  // `while` is true.
  keyword: contentValue("keyword"),
  // A named value that is several style properties, for a text of `oneLine`: while none of these
  // arguments asks for more lines.
  styles: contentValue("styles"),
  // A color of the widget itself, such as the one a color button holds.
  color: contentValue("color"),
  // A number written as text, with as many decimals as another argument says, or `else`. It
  // is the value itself or the argument `of`, and it can give the control a `variant`.
  written(found, value, { rule, given }) {
    const number = rule.of ? given[rule.of] : value;
    if (!Number.isFinite(number)) return false;
    put(found, rule.written, [number.toFixed(given[rule.decimals] ?? rule.else ?? 0)]);
    if (rule.variant) found.variant ??= rule.variant;
  },
  // The keys of a shortcut, one after the other.
  keys(found, value, { rule }) {
    const keys = acceleratorKeys(value);
    if (!keys) return false;
    put(found, rule.keys, keys);
    // `word`, `word-2` and so on: the keys with more than a letter, which are wider.
    const words = keys.flatMap((key, at) => ([...key].length > 1 ? [at] : []));
    words.forEach((at, index) => (found.numbers[index ? `word-${index + 1}` : "word"] = at));
  },
  // A shortcut in one text, as a menu writes it: a key and the argument with its modifiers.
  shortcut(found, value, { rule, given }) {
    const keys = acceleratorKeys(acceleratorOf(value, given[rule.shortcut]));
    if (!keys) return false;
    found.children.push(keys.join("+"));
  },
  // The same for a menu of Flutter, from the object that names the keys.
  activator(found, value, { rule, speaker }) {
    const text = shortcutText(value ?? undefined, speaker);
    if (text === undefined) return false;
    put(found, rule.activator, [text]);
  },
  // The same for a menu of macOS, which writes the modifiers as signs.
  signs(found, value, { rule, given }) {
    const keys = keySigns(value, given[rule.signs]);
    if (!keys) return false;
    const [key, signs] = keys;
    if (key) put(found, "shortcut", [key]);
    if (signs) put(found, "shortcut-modifiers", [signs]);
  },
  // A text in the markup of Pango, or a plain one while the argument `by` is not true.
  markup(found, value, { rule, given }) {
    if (!isText(value)) return false;
    const read = rule.by && given[rule.by] !== true ? [value] : pangoMarkup(value);
    if (!read) return false;
    const items = read.every(isText) ? [read.join("")] : [{ type: "markup", declares: [["display", "block"]], children: read }];
    if (rule.markup === "children") found.children.push(...items);
    else put(found, rule.markup, items);
  },
  // One of several icons, by where the value of the control lies in its range: the first for
  // the lowest value, the second for the highest, and the others evenly between them.
  icons: contentValue("icons"),
  // The pages of a container that shows one of them: their titles, and what the current holds.
  pages: contentValue("pages"),
  // An argument the model has no place for, which changes nothing at these values.
  only: contentValue("only"),
  // An argument that code reads. What the code made of it is in another argument, and without
  // that the value stays open.
  through: contentValue("through"),
  // Something the control draws itself while the value is true, such as a busy ring.
  shows: contentValue("shows"),
  decorations,
  ...hiddenTextActions,
  ...collectionActions,
  ...pagingActions,
  ...sceneWindowActions,
  ...scrollViewActions,
  ...attachedImageActions,
  ...edgeActions,
  ...sizingActions,
  ...movedContentActions,
  ...groundActions,
  ...pagePictureActions,
  ...plainButtonActions,
  ...partImageActions,
  ...sheetActions,
  ...flutterActions,
  ...gtkShortcutsActions,
  ...preparedActions,
  ...pagedRowsActions,
  ...cellPulseActions,
  ...gtkAboutActions,
  ...gtkAppsActions,
  ...maskActions,
  ...paletteActions,
  ...stripActions,
  ...gtkCellActions,
  ...gtkFontsActions,
  ...annotatedTextActions,
  // One name or a list of names, each of which is a state, the variant or a number of the
  // control, 1 for a part that is there. Content of its own class, such as another track,
  // goes by the name of the class. `beside` has other marks for a widget that has that argument too.
  marks: contentValue("marks"),
  // A size that is larger than another one, such as a screen that is wider than high.
  exceeds: contentValue("exceeds"),
  // The marks of a slider, each with its value, its side and perhaps a text in markup. The first
  // on a side is the number `NAME-1` of the control, and its text the slot of that name.
  ticks(found, value, { rule, given }) {
    if (!Array.isArray(value)) return false;
    const names = appearance("content", { action: "ticks", sides: rule.ticks, items: value.map((item) => ({
      key: String(item?.arguments?.[rule.at]), valid: Number.isFinite(item?.arguments?.value),
    })) });
    let index = 0;
    for (const { arguments: tick } of value) {
      const name = names[index++];
      if (!name) return false;
      found.numbers[name] = tick.value;
      const text = tick[rule.text];
      if (text != null && ACTIONS.markup(found, text, { rule: { markup: name }, given }) === false) return false;
    }
  },
  // A named entry of the platform, with the text, the icon, the numbers, the variant or the part
  // of a date control it always has. Several arguments can take their names from one list of the platform.
  stands: contentValue("stands"),
  // The entries of a list, each in a place of its own, or in that which a style has for it. An
  // entry without a place is not on screen, such as the second page of a stack.
  places: contentValue("places"),
  // Content in a named place of the control.
  slot: contentValue("slot"),
  // A text that shows one character in place of each of its own.
  state: contentValue("state"),
  // A radio button is on when its own value is that of the group.
  equals: contentValue("equals"),
  range: contentValue("range"),
  // A number of the control, such as the buffered part of a slider. A part that is there or
  // not, such as a close button, counts as one or none. With `among` it is the place of the
  // entry that carries the value. A `callback` counts when there is one. `times` names another
  // argument that it is multiplied by, with the usual value of that one; none is no number then.
  amount: contentValue("amount"),
  // A date or a time. What it shows depends on the other ones (calendar-values.mjs).
  calendar(found, value, { rule }) {
    if (!isCalendarValue(rule.calendar, value)) return false;
    Object.assign(found.calendar, calendarParts(rule.calendar, value));
  },
  // The item of the control that is selected: by its place, by its value or by a list that
  // says it for each one.
  select(found, value, { rule }) {
    const values = [value].flat();
    const mode = plan("selection", { array: Array.isArray(value), items: values.map((one) => isNode(one) ? "node" : typeof one), index: Number.isInteger(value), none: value === null });
    if (!mode) return false;
    if (mode === "nodes") Object.assign(found.numbers, rule.numbers);
    const is = mode === "flags" ? (_, index) => value[index] : mode === "index" ? (_, index) => index === value : (item) => values.some((one) => isDeepStrictEqual(item, one));
    found.select = { rule, is };
  },
  selectBy(found, value, { rule, given }) {
    const values = [value].flat();
    // What the group says about its selected items, such as the icon they show.
    const more = Object.fromEntries((rule.with ?? []).filter((name) => own(given, name) != null).map((name) => [name, given[name]]));
    found.select = { rule: { select: rule.is, on: rule.on, more }, is: (item) => values.includes(carrierOf(item).arguments?.[rule.selectBy]) };
  },
  // How many parts a place of the control has: those the application left out are empty.
  length: contentValue("length"),
  // A map from values to the content of each segment.
  entries: contentValue("entries"),
  // A closed list shows the item that is chosen, by its value or its place.
  chosen: contentValue("chosen"),
  rows,
  mesh(found, value, { given }) {
    const layers = meshView(given);
    if (layers) found.style.push(["fillLayers", layers]);
    return Boolean(layers);
  },
  particles(found, value, { given, platform }) {
    const read = particles(given, platform);
    if (!read) return false;
    found.particles = read.particles;
    found.unresolved.push(...read.unresolved);
  },
};
