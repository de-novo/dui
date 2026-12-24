// What each kind of rule in rules/input/content.v1.json does with the value of an argument.
import { isDeepStrictEqual } from "node:util";
import { attachedImageActions } from "./attached-images.mjs";
import { acceleratorKeys, acceleratorOf, keySigns } from "./accelerators.mjs";
import { annotatedTextActions } from "./annotated-texts.mjs";
import { barOfTabsActions } from "./bar-of-tabs.mjs";
import { browse } from "./browser-columns.mjs";
import { accessories } from "./cell-accessories.mjs";
import { calendarParts, isCalendarValue } from "./calendar-values.mjs";
import { namedEntries } from "./content-rules.mjs";
import { iconSymbol } from "./icon-names.mjs";
import { beside, isAnchored, overlay, standing } from "./overlays.mjs";
import { grid } from "./cell-grids.mjs";
import { stack } from "./page-bars.mjs";
import { cellPulseActions } from "./cell-pulses.mjs";
import { gtkAboutActions } from "./gtk-about.mjs";
import { gtkAppsActions } from "./gtk-apps.mjs";
import { paletteActions } from "./menu-palettes.mjs";
import { gtkCellActions } from "./gtk-cells.mjs";
import { gtkFontsActions } from "./gtk-fonts.mjs";
import { pagedRowsActions } from "./paged-rows.mjs";
import { panelListActions } from "./panel-lists.mjs";
import { pangoMarkup } from "./pango-markup.mjs";
import { meshView } from "./mesh-gradient.mjs";
import { pagePictureActions } from "./page-pictures.mjs";
import { partImageActions } from "./part-images.mjs";
import { particles } from "./particle-facts.mjs";
import { plainButtonActions } from "./plain-buttons.mjs";
import { sharedItems } from "./shared-items.mjs";
import { card, sharePreview } from "./share-previews.mjs";
import { sheetActions } from "./sheet-detents.mjs";
import { ungrouped } from "./entry-groups.mjs";
import { outline } from "./snapshot-rows.mjs";
import { evenTicks, stepTicks } from "./slider-ticks.mjs";
import { spellingActions } from "./spelling-suggestions.mjs";
import { stepsActions } from "./steps.mjs";
import { collectionActions } from "./collection-grids.mjs";
import { edgeActions } from "./edge-rooms.mjs";
import { sizingActions } from "./offered-room.mjs";
import { maskActions } from "./shown-states.mjs";
import { stripActions } from "./strip-items.mjs";
import { treeActions } from "./tree-rows.mjs";
import { column, panes } from "./split-panes.mjs";
import { buttons, tabs } from "./tab-pages.mjs";
import { columns, rows, table } from "./table-rows.mjs";
import { formatFacts, formatRows, formatWord } from "./text-formats.mjs";
import { decorations } from "./window-decorations.mjs";
import { fieldLinesActions } from "./field-lines.mjs";
import { shortcutText } from "./flutter-shortcuts.mjs";
import { groundActions } from "./grounds.mjs";
import { gtkShortcutsActions } from "./gtk-shortcuts.mjs";
import { hosted, windowTabs } from "./window-tabs.mjs";
import { runs } from "./text-runs.mjs";
import { selects, selectsTexts } from "./text-selection.mjs";
import { output, pieces } from "./written-values.mjs";
import { hiddenTextActions } from "./hidden-text.mjs";
import { movedContentActions } from "./moved-content.mjs";
import { pagingActions } from "./paging-view.mjs";
import { sceneWindowActions } from "./scene-windows.mjs";
import { scrollViewActions } from "./scroll-views.mjs";
import { wheelBandActions } from "./wheel-bands.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isText = (value) => typeof value === "string";
const isNode = (value) => !!value && typeof value === "object" && isText(value.type);
const put = (found, slot, items) => (found.slots[slot] ??= []).push(...items);

// The value of a rule for this class: arguments that change how a name reads.
const optionsOf = (rule, given) =>
  Object.fromEntries(Object.entries(rule.options ?? {}).map(([option, argument]) => [option, given[argument]]));

// `Input` of `DisplayMode.Input`.
const lastName = (value) => (isText(value) ? value.split(".").at(-1) : value);

const text = (value) => (typeof value === "number" ? String(value) : value);

function list(value) {
  const items = (Array.isArray(value) ? value : [value]).map(text).filter((item) => item !== null);
  return items.every((item) => isText(item) || isNode(item) || item?.control) ? items : undefined;
}

const hex = (character) => character.codePointAt(0).toString(16);

/** An icon of a font the application names itself, by code point or character. */
function fontIcon({ fontFamily, fontPackage, fontFamilyFallback, matchTextDirection }, point) {
  const character = Number.isInteger(point) && point > 0 && point <= 0x10ffff ? String.fromCodePoint(point) : point;
  if (!isText(character) || [...character].length !== 1) return;
  // XAML lists several families with commas; a Flutter package prefixes its own.
  const named = [fontFamily].flat().filter(isText).flatMap((name) => name.split(","));
  const families = [...named, ...(fontFamilyFallback ?? [])].map((name) => name.trim().replace(/^.*#/, "")).filter(Boolean);
  if (!families.length) return;
  const symbol = {
    set: "custom",
    name: `U+${hex(character).toUpperCase().padStart(4, "0")}`,
    glyph: { character, families: families.map((name) => (fontPackage ? `packages/${fontPackage}/${name}` : name)) },
  };
  return { symbol, mirrored: matchTextDirection === true };
}

// A part of a control that the platform makes itself, such as one segment. `controlTree`
// gives it the look of the control around it. `part` is its kind, or its kind and variant.
export const partOf = (item, part, state = []) => ({ control: { ...(isText(part) ? { kind: part } : part), ...(state.length ? { state } : {}) }, content: [item] });

// The item that carries a value of the application: a part made for it, such as a segment, holds it.
const carrierOf = (item) => (item.control && item.content?.length === 1 ? item.content[0] : item);

/** What the application chose: a value, or with `among` the one value that all of its sources
 * have in the field of that name. */
function wantedOf(rule, given) {
  const sources = own(given, rule.among);
  if (!Array.isArray(sources)) return given[rule.chosen];
  const values = new Set(sources.map((source) => source?.[given[rule.chosen]]));
  return values.size === 1 ? [...values][0] : undefined;
}

// `GtkScaleButton:icons`: two icons share the range in halves.
function iconAt([lowest, highest = lowest, ...between], at) {
  if (!between.length) return at < 0.5 ? lowest : highest;
  if (at <= 0) return lowest;
  if (at >= 1) return highest;
  return between[Math.min(Math.floor(at * between.length), between.length - 1)];
}

/// How UIKit's content modes that scale place a picture.
const FITS = { scaleToFill: "fill", scaleAspectFit: "contain", scaleAspectFill: "cover", center: "none" };
const fitted = (item, fit) => ({ ...item, declares: [["width", "100%"], ["height", "100%"], ["replacedContentFit", fit]] });

/** What each rule does with a value. An action adds to `found` and answers `false` for a value
 * it does not understand. `read` reads the content of a widget inside the value. */
/** Adds `state checked`, `variant outlined` or `number depth=1`. */
function addMark(found, mark) {
  const [field, fact] = mark?.split(" ") ?? [];
  if (field === "state") found.states.push(fact);
  if (field === "variant") found.variant = fact;
  if (field !== "number") return;
  const [name, number = 1] = fact.split("=");
  found.numbers[name] = Number(number);
}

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
  formatRows,
  formatFacts,
  formatWord,
  sharedItems,
  sharePreview,
  card,
  evenTicks,
  stepTicks,
  output,
  pieces,
  runs,
  // Child widgets, or a text written as one.
  children(found, value, { rule }) {
    const items = list(value);
    if (!items) return false;
    found.children.push(...(rule.item ? items.map((item) => partOf(item, rule.item)) : items));
  },
  // What code of the app makes of the content, which shows in its place.
  replaces(found, value) {
    const items = list(value);
    if (!items) return false;
    found.children = items;
  },
  // A text whose lines the widget may run together, with a sign where each of them ended.
  paragraph(found, value, { rule, given }) {
    if (!isText(value)) return false;
    found.children.push(given[rule.paragraph] === true ? value.replace(/\r\n|[\n\r\u2029]/g, "\u21b5") : value);
  },
  // Content over the screen or next to the widget, in a control of its own when `draws` says so.
  overlay(found, value, { rule }) {
    const all = value === null ? [] : list(value);
    if (!all) return false;
    // Nothing below an entry that covers the place shows.
    const items = all.slice(Math.max(0, all.findLastIndex((item) => rule.covers && item.arguments?.[rule.covers] === true)));
    if (!items.length) return;
    const held = rule.draws ? [{ control: { kind: rule.draws }, content: items }] : items;
    // Entries that each fill the place lie over each other (`each`).
    found.children.push(...(rule.each ? held.map((item) => overlay(rule.overlay, [item])) : [overlay(rule.overlay, held)]));
    if (isAnchored(rule.overlay)) found.style.push(["position", "relative"]);
  },
  // A view that fills the widget behind all that it shows.
  // Where the content of a slot stands in the room of the slot.
  standsIn(found, value, { rule }) {
    const placed = (found.slots[rule.standsIn] ?? []).map((view) => standing(view, lastName(value)));
    if (!placed.length || !placed.every(Boolean)) return false;
    found.slots[rule.standsIn] = placed;
  },
  behind(found, value) {
    if (!isNode(value)) return false;
    found.children = [overlay("filled", [value]), { type: "content", declares: [["position", "relative"]], children: found.children }];
    found.style.push(["position", "relative"]);
  },
  // A bar that takes room from what the widget shows, at the edge that another argument names.
  barAt(found, value, { rule, given }) {
    if (!isNode(value)) return false;
    const edge = own(rule.barAt, lastName(given[rule.by]) ?? "default");
    if (!edge) return false;
    const shown = found.children.length === 1 ? found.children[0] : { type: "content", children: found.children };
    found.children = [beside(shown, [value], { edge, alignment: "fill", gap: 0 })];
  },
  // Several children in one object, such as a list delegate.
  inline(found, value, { platform, read }) {
    if (!isNode(value)) return ACTIONS.children(found, value);
    const inner = read({ platform, ...value });
    // Only children move over: an object that holds anything else is not such a list.
    const slots = Object.keys(inner.slots).length + Object.keys(inner.rest).length;
    if (inner.unresolved.length || inner.symbol || inner.image || slots) return false;
    found.children.push(...inner.children);
  },
  // A class that shows every picture as an icon (`asIcon`) has a size of its own for it.
  image(found, value, { platform, rule, read }) {
    if (isNode(value)) {
      const inner = read({ platform, ...value });
      if (!inner.image && !inner.symbol) return false;
      Object.assign(found, { image: inner.image, symbol: inner.symbol });
      found.style.push(...inner.style.filter(([property]) => !(rule.asIcon && property === "fontSize")));
      found.unresolved.push(...inner.unresolved);
    } else {
      if (!isText(value) || !value) return false;
      found.image = value;
    }
  },
  // The first picture of a sequence, which shows while the sequence has not begun.
  firstPicture(found, value, context) {
    return list(value)?.length ? ACTIONS.image(found, list(value)[0], context) : false;
  },
  symbol(found, value, { platform, rule, given, apple, read }) {
    if (isNode(value)) return ACTIONS.image(found, value, { platform, rule, read });
    // `Icons.adaptive` has two icons for a name: `apple` says the app runs on iOS or macOS.
    const icon = iconSymbol(rule.symbol, value, { ...optionsOf(rule, given), apple });
    if (!icon) return false;
    found.symbol = icon.symbol;
    if (icon.mirrored) found.style.push(["contentMirroring", "rtl"]);
  },
  glyph(found, value, { rule, given }) {
    const options = optionsOf(rule, given);
    const icon = fontIcon({ ...options, fontFamily: options.fontFamily ?? rule.family }, value);
    if (!icon) return false;
    found.symbol = icon.symbol;
    if (icon.mirrored) found.style.push(["contentMirroring", "rtl"]);
  },
  // The one child that shows, by its place.
  pick(found, value) {
    if (value !== null && !Number.isInteger(value)) return false;
    found.pick = value;
  },
  // A number of a style property. `none` is the one that sets nothing.
  number(found, value, { rule }) {
    if (value === rule.none) return;
    if (!Number.isFinite(value)) return false;
    found.style.push([rule.number, value]);
  },
  // A named value of a style property. Its names can mean something else while the argument
  // `while` is true.
  keyword(found, value, { rule, given }) {
    const keyword = own(given[rule.while] === true ? rule.then : rule.values, value);
    if (keyword === undefined) return false;
    if (keyword === null) return;
    found.style.push([rule.keyword, keyword]);
  },
  // A named value that is several style properties, for a text of `oneLine`: while none of these
  // arguments asks for more lines.
  styles(found, value, { rule, given }) {
    const styles = own(rule.styles, value);
    if (!styles || (rule.oneLine ?? []).some((name) => given[name] > 1)) return false;
    found.style.push(...Object.entries(styles));
  },
  // A color of the widget itself, such as the one a color button holds.
  color(found, value, { rule }) {
    if (value === null && rule.none) return void found.style.push([rule.color, rule.none]);
    if (!isText(value) || !/^#[0-9a-f]{6}([0-9a-f]{2})?$/i.test(value)) return false;
    found.style.push([rule.color, { kind: "color", value: value.toLowerCase() }]);
  },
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
  icons(found, value, { rule, given }) {
    const [minimum, maximum] = rule.within.map((name) => given[name]);
    const at = ((given.value ?? minimum) - minimum) / (maximum - minimum);
    if (!Array.isArray(value) || !value.length || !Number.isFinite(at)) return false;
    put(found, "icon", [{ type: rule.icons, arguments: { [rule.name]: iconAt(value, at) } }]);
  },
  // The pages of a container that shows one of them: their titles, and what the current holds.
  pages(found, value, { rule, given }) {
    if (!Array.isArray(value) || !value.every(isNode)) return false;
    const index = given[rule.current] ?? 0;
    const current = value[index]?.arguments ?? {};
    put(found, "pages", value.map(({ arguments: page }) => page?.[rule.title] ?? ""));
    for (const [slot, name] of [["title", rule.title], ["content", rule.pages]]) if (current[name] !== undefined) put(found, slot, [current[name]]);
    found.numbers.index = index;
  },
  // An argument the model has no place for, which changes nothing at these values.
  only(found, value, { rule }) {
    if (!rule.only.includes(value)) return false;
  },
  // An argument that code reads. What the code made of it is in another argument, and without
  // that the value stays open.
  through(found, value, { rule, given }) {
    if (![rule.through].flat().some((name) => own(given, name) !== undefined)) return false;
  },
  // Something the control draws itself while the value is true, such as a busy ring.
  shows(found, value, { rule }) {
    if (typeof value !== "boolean") return false;
    if (!value) return;
    found.replaced.add(rule.in);
    found.slots[rule.in] = [{ control: { kind: rule.shows }, content: [] }];
  },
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
  ...barOfTabsActions,
  ...fieldLinesActions,
  ...gtkShortcutsActions,
  ...spellingActions,
  ...stepsActions,
  ...pagedRowsActions,
  ...panelListActions,
  ...cellPulseActions,
  ...gtkAboutActions,
  ...gtkAppsActions,
  ...maskActions,
  ...paletteActions,
  ...stripActions,
  ...gtkCellActions,
  ...gtkFontsActions,
  ...treeActions,
  ...wheelBandActions,
  ...annotatedTextActions,
  // One name or a list of names, each of which is a state, the variant or a number of the
  // control, 1 for a part that is there. Content of its own class, such as another track,
  // goes by the name of the class. `beside` has other marks for a widget that has that argument too.
  marks(found, value, { rule, given: all }) {
    const other = Object.keys(rule.beside ?? {}).find((name) => own(all, name) !== undefined);
    const marks = other ? rule.beside[other] : rule.marks;
    for (const given of [value].flat()) {
      const mark = own(marks, lastName(isNode(given) ? given.type : given));
      if (mark === undefined) return false;
      for (const one of [mark].flat()) addMark(found, one);
    }
  },
  // A size that is larger than another one, such as a screen that is wider than high.
  exceeds(found, value, { rule, given }) {
    const other = given[rule.exceeds];
    if (![value, other].every(Number.isFinite)) return false;
    if (value > other) addMark(found, rule.mark);
  },
  // The marks of a slider, each with its value, its side and perhaps a text in markup. The first
  // on a side is the number `NAME-1` of the control, and its text the slot of that name.
  ticks(found, value, { rule, given }) {
    if (!Array.isArray(value)) return false;
    const counts = {};
    for (const { arguments: tick } of value) {
      const side = own(rule.ticks, tick?.[rule.at]);
      if (!side || !Number.isFinite(tick.value)) return false;
      const name = `${side}-${(counts[side] = (counts[side] ?? 0) + 1)}`;
      found.numbers[name] = tick.value;
      const text = tick[rule.text];
      if (text != null && ACTIONS.markup(found, text, { rule: { markup: name }, given }) === false) return false;
    }
  },
  // A named entry of the platform, with the text, the icon, the numbers, the variant or the part
  // of a date control it always has. Several arguments can take their names from one list of the platform.
  stands(found, value, { platform, rule }) {
    const entries = isText(rule.stands) ? namedEntries(platform, rule.stands) : rule.stands;
    const entry = own(entries, lastName(value));
    if (!entry) return false;
    const { numbers, calendar, variant, ...slots } = entry;
    if (variant) found.variant = variant;
    Object.assign(found.numbers, numbers);
    Object.assign(found.calendar, calendar);
    for (const [slot, item] of Object.entries(slots)) put(found, slot, [item]);
  },
  // The entries of a list, each in a place of its own, or in that which a style has for it. An
  // entry without a place is not on screen, such as the second page of a stack.
  places(found, value, { rule, given }) {
    const items = list(value);
    if (!items) return false;
    const places = own(rule.in, lastName(given[rule.in?.by])) ?? rule.places;
    items.forEach((item, index) => {
      const place = places[Math.min(index, places.length - 1)];
      if (place) put(found, place, [item]);
    });
  },
  // Content in a named place of the control.
  slot(found, written, { rule, given, speaker }) {
    // A title that is too long for its place gives way to a word of the platform.
    const value = isText(written) && written.length > rule.atMost ? speaker.say(rule.longer) : written;
    const items = value === null ? [] : list(ungrouped(value, rule.groups));
    if (!items || (rule.needed && !items.length)) return false;
    // A number that the control writes as well.
    if (rule.counts && Number.isFinite(value)) found.numbers[rule.counts] = value;
    if (rule.before) {
      found.first.push(...items);
      return;
    }
    if (rule.over) {
      found.replaced.add(rule.slot);
      found.slots[rule.slot] = [];
    }
    // Content of a class, or a text of one character, that has a place of its own in the control.
    const placeOf = (item) => (isText(item) && [...item].length === 1 ? rule.letter : own(rule.typed, isNode(item) ? lastName(item.type) : undefined)) ?? rule.slot;
    // A source of a picture, such as an `ImageProvider`, covers its place in the control.
    if (rule.picture) items.splice(0, items.length, ...items.map((image) => fitted({ type: rule.picture, arguments: { image } }, "cover")));
    // A picture behind the content of the control fills its place as another argument says.
    const fit = rule.fitted && own(FITS, lastName(given[rule.fitted] ?? "scaleToFill"));
    if (rule.fitted && !fit) return false;
    if (fit) items.splice(0, items.length, ...items.map((item) => fitted(item, fit)));
    // The height of a picture that keeps it is not known.
    if (items.includes(undefined)) return false;
    // An entry that is an object, not a widget, shows one of its arguments.
    const said = rule.words ? items.map((item) => (isNode(item) ? speaker.complete(item, rule.words) : item)) : items;
    const shown = rule.entry ? said.map((item) => (isNode(item) && Object.hasOwn(item.arguments ?? {}, rule.entry) ? item.arguments[rule.entry] : item)) : items;
    if (shown.length) addMark(found, rule.mark);
    for (const item of shown) put(found, placeOf(item), [rule.item ? partOf(item, rule.item) : item]);
    // The one entry of another sort, such as the one that deletes, by its place.
    for (const [number, [argument, sort]] of Object.entries(rule.numbered ?? {})) {
      const at = items.findIndex((item) => lastName(item.arguments?.[argument]) === sort);
      if (at >= 0) found.numbers[number] = at;
    }
  },
  // A text that shows one character in place of each of its own.
  state(found, value, { rule }) {
    if (typeof value !== "boolean") return false;
    if (value === (rule.on ?? true)) found.states.push(rule.state);
  },
  // A radio button is on when its own value is that of the group.
  equals(found, value, { rule, given }) {
    if (value === given[rule.equals]) found.states.push(rule.is);
  },
  range(found, value, { rule }) {
    if (!Array.isArray(value) || value.length !== 2 || !value.every(Number.isFinite)) return false;
    rule.range.forEach((name, index) => (found.numbers[name] = value[index]));
  },
  // A number of the control, such as the buffered part of a slider. A part that is there or
  // not, such as a close button, counts as one or none. With `among` it is the place of the
  // entry that carries the value. A `callback` counts when there is one. `times` names another
  // argument that it is multiplied by, with the usual value of that one; none is no number then.
  amount(found, value, { rule, given }) {
    if (rule.callback) return value === null || (found.numbers[rule.amount] = 1);
    const place = rule.among && [given[rule.among] ?? []].flat().findIndex((entry) => rule.by.some((name) => entry?.arguments?.[name] === value));
    const number = place ?? (typeof value === "boolean" ? Number(value) : value);
    if (place === -1) return false;
    if (!Number.isFinite(number)) return false;
    const by = rule.times ? (given[rule.times.of] ?? rule.times.usual) : 1;
    if (!Number.isFinite(by)) return false;
    if (rule.times && number * by === 0) return;
    found.numbers[rule.amount] = number * by + (rule.plus ?? 0);
  },
  // A date or a time. What it shows depends on the other ones (calendar-values.mjs).
  calendar(found, value, { rule }) {
    if (!isCalendarValue(rule.calendar, value)) return false;
    Object.assign(found.calendar, calendarParts(rule.calendar, value));
  },
  // The item of the control that is selected: by its place, by its value or by a list that
  // says it for each one.
  select(found, value, { rule }) {
    if (Array.isArray(value) && value.every((one) => typeof one === "boolean")) {
      found.select = { rule, is: (_, index) => value[index] };
      return;
    }
    const values = [value].flat();
    if (value !== null && !Number.isInteger(value) && !values.every(isNode)) return false;
    if (values.some(isNode)) Object.assign(found.numbers, rule.numbers);
    found.select = { rule, is: (item, index) => index === value || values.some((one) => isNode(one) && isDeepStrictEqual(item, one)) };
  },
  selectBy(found, value, { rule, given }) {
    const values = [value].flat();
    // What the group says about its selected items, such as the icon they show.
    const more = Object.fromEntries((rule.with ?? []).filter((name) => own(given, name) != null).map((name) => [name, given[name]]));
    found.select = { rule: { select: rule.is, on: rule.on, more }, is: (item) => values.includes(carrierOf(item).arguments?.[rule.selectBy]) };
  },
  // How many parts a place of the control has: those the application left out are empty.
  length(found, value, { rule }) {
    if (!Number.isInteger(value) || value < 0) return false;
    const parts = found.slots[rule.length] ?? [];
    found.slots[rule.length] = Array.from({ length: value }, (_, index) => parts[index] ?? partOf("", rule.item));
  },
  // A map from values to the content of each segment.
  entries(found, value, { rule, given }) {
    if (!value || typeof value !== "object" || Array.isArray(value)) return false;
    const disabled = new Set([given[rule.disabled] ?? []].flat().map(String));
    const stateOf = (key) => [...(disabled.has(key) ? ["disabled"] : []), ...(key === String(given[rule.entries]) ? ["selected"] : [])];
    const items = Object.entries(value).map(([key, item]) => partOf(item, rule.item, stateOf(key)));
    put(found, "content", items);
  },
  // A closed list shows the item that is chosen, by its value or its place.
  chosen(found, value, { rule, given }) {
    // A list that always has a choice starts with its first item.
    const wanted = wantedOf(rule, given) ?? (rule.first ? 0 : undefined);
    if (wanted === undefined) return !Object.hasOwn(given, rule.among);
    const items = Array.isArray(value) ? value : (value?.arguments?.strings ?? [value]);
    const item = rule.at ? items[wanted] : items.find((candidate) => candidate?.arguments?.[rule.by ?? "value"] === wanted);
    if (item === undefined) return false;
    // Without `label` the item is what shows.
    const label = isText(item) || !rule.label ? item : rule.label.map((name) => item.arguments?.[name]).find((part) => part !== undefined);
    const shown = label === undefined ? undefined : list(label);
    if (!shown) return false;
    put(found, rule.into, shown);
  },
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
