// Turns the facts of a platform widget into the `control` of a source-model element. The
// table rules/controls/bindings.v1.json says which class is which control and what its
// arguments mean; the look tables next to it say what the control looks like.
import { readFileSync } from "node:fs";
import { tintAt } from "./app-tint.mjs";
import { withModelNames, withOwnConstraints } from "./auto-layout-tree.mjs";
import { barSlots } from "./bar-items.mjs";
import { calendarOf, calendarParts } from "./calendar-values.mjs";
import { settled } from "./widget-changes.mjs";
import { changeRules, contentRules, nameIn, themeRules } from "./content-rules.mjs";
import { dialogSlots } from "./dialog-buttons.mjs";
import { offeredRoom } from "./offered-room.mjs";
import { withCurrentTab } from "./current-tab.mjs";
import { withCounter } from "./field-counter.mjs";
import { asCall, withContentColors } from "./content-colors.mjs";
import { withDeviceParts } from "./device-parts.mjs";
import { iconsInside, usualIcons, withIcons } from "./icon-theme.mjs";
import { withWindow } from "./opened-windows.mjs";
import { declarations, defaultContent, readContent, withBetween, withSelected } from "./content-facts.mjs";
import { composedArguments } from "./composed-widgets.mjs";
import { atPlace, statesAt } from "./environment-values.mjs";
import { themed } from "./theme-arguments.mjs";
import { colorReaders, withThemeColors } from "./theme-colors.mjs";
import { constructed } from "./named-constructors.mjs";
import { withLastLetter } from "./hidden-text.mjs";
import { withInlineContent } from "./annotated-texts.mjs";
import { standIn, withoutResult } from "./called-widgets.mjs";
import { withLayout } from "./included-layouts.mjs";
import { withLazyItems } from "./lazy-items.mjs";
import { withModelRows } from "./gtk-model-lists.mjs";
import { withWheelBands } from "./flutter.mts";
import { slidDeclarations, withMovedBar } from "./moved-bars.mjs";
import { withMovedDrawer } from "./moved-drawers.mjs";
import { withOverflow } from "./overflow-items.mjs";
import { asWindow, withAnchor, withButtonOrder, withPeekingSheet, withScrim } from "./own-windows.mjs";
import { withRestingCarousel } from "./resting-carousels.mjs";
import { withImpliedParts, withRoute } from "./route-bars.mjs";
import { withoutLimit } from "./scroll-room.mjs";
import { startPadding, withStart } from "./start-items.mjs";
import { speakerAt, withLanguage, withWords } from "./local-words.mjs";
import { shownParts, withChildParts } from "./declared-parts.mjs";
import { controlParts, dressItems, factsOfInner, factsOfOuter, splitFacts } from "./control-parts.mjs";
import { factsInside, namedArguments } from "./named-arguments.mjs";
import { withStoppedValues } from "./stopped-animations.mjs";
import { withParts } from "./table-parts.mjs";
import { selectIn } from "./text-selection.mjs";
import { besideTarget } from "./tooltips.mjs";

const { platforms } = JSON.parse(
  readFileSync(new URL("../../rules/controls/bindings.v1.json", import.meta.url), "utf8"),
);
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const lookOf = (platform) => own(platforms, platform)?.look;
const isText = (value) => typeof value === "string";
const isNode = (value) => !!value && typeof value === "object" && isText(value.type);
const isContent = (value) =>
  isText(value) || isNode(value) || (Array.isArray(value) && value.every((v) => isText(v) || isNode(v)));

const wordEnd = (value) => (isText(value) ? value.split(".").at(-1) : value);

/** What a table says of a constant, by its full or its last name. `null` stands for one that
 * changes nothing, `undefined` for one that the table does not know. */
function wordOf(words, value) {
  const name = [value, wordEnd(value)].find((name) => Object.hasOwn(words, name));
  if (name !== undefined) return words[name];
  return value === null ? null : undefined;
}

/** The numbers that an object or a constant gives a control, such as the two steps of a density or
 * the shape of a track: `named` has those of each constant or class, and `fields` the number that
 * each argument of the object is. */
function numbersOf({ named = {}, fields = {} }, value) {
  const given = isNode(value) ? Object.entries(value.arguments ?? {}) : [];
  if (!given.every(([name, one]) => own(fields, name) && Number.isFinite(one))) return;
  const word = isText(value) || value === null || isNode(value) ? wordOf(named, isNode(value) ? value.type : value) : wordOf(named, String(value));
  if (word === undefined && !given.length) return;
  return { ...word, ...Object.fromEntries(given.map(([name, one]) => [fields[name], one])) };
}

/** What a rule says while another argument, `per`, has the value it has: a corner style means another
 * radius for each size of a button, and a border shows only on a page without tabs. */
function atOther({ per, of, ...rule }, given) {
  return per ? { ...rule, ...own(of, wordEnd(given[per])) } : rule;
}

/** The two ends of a range, from a list or from an object with a name for each. */
const endsOf = (value) => (isNode(value) ? [value.arguments?.start, value.arguments?.end] : value);

/** The binding of a class, by its full name or by its name after a known package. */
export function bindingFor(platform, type) {
  const table = own(platforms, platform);
  if (!table || !isText(type)) return;
  const made = constructed(platform, type);
  if (made && !Object.hasOwn(table.classes, type)) return { ...bindingFor(platform, made.type), ...made.said };
  const names = [type, ...(table.prefixes ?? []).map((prefix) => prefix + type)];
  // A full name of a package whose classes the table lists by their short name.
  for (const prefix of table.prefixes ?? []) if (type.startsWith(prefix)) names.push(type.slice(prefix.length));
  const name = names.find((candidate) => Object.hasOwn(table.classes, candidate));
  // A second look of a platform reads the arguments that every class has as the first does.
  const shared = table.arguments ?? own(platforms, table.extends)?.arguments ?? {};
  if (!name) return;
  // `like`: a class that is made as another one is.
  const { like, ...said } = table.classes[name];
  return { look: table.look, ...own(table.classes, like), ...said, shared };
}

/** The arguments of a widget. Those that decide its kind come first, in the order of the table, since
 * others mean something else for each kind; the last of them wins. One with `over` decides for the
 * others wherever it stands, so it comes last: a button without a border has none in any style. */
function kindFirst(given, rules = {}) {
  const deciding = Object.keys(rules).filter((name) => (rules[name]?.kindWhen || rules[name]?.kind) && Object.hasOwn(given, name));
  const others = Object.keys(given).filter((name) => !deciding.includes(name));
  const [last, usual] = [true, false].map((over) => others.filter((name) => Boolean(rules[name]?.over) === over));
  return [...deciding, ...usual, ...last].map((name) => [name, given[name]]);
}

/** The control of a widget, with the content of its slots and the arguments that are not
 * understood. `undefined` for a class that is no platform control. */
export function readControl({ platform, type, arguments: given = {}, style }) {
  const binding = bindingFor(platform, type);
  if (!binding) return;
  const found = { kind: binding.kind, variant: binding.variant, size: binding.size, state: new Set(binding.state) };
  Object.assign(found, own(binding.styles, style));
  const numbers = { ...binding.numbers };
  const slots = {};
  const unresolved = [];
  const hidden = [];
  const put = (slot, value) => (slots[slot] ??= []).push(...(Array.isArray(value) ? value : [value]));

  const read = (said, value) => {
    const rule = atOther(said, given);
    if (rule.by) {
      const type = value === null ? "null" : typeof value;
      const branch = own(rule, rule.by === "type" ? type : found.kind) ?? rule.default;
      return branch ? read(branch, value) : false;
    }
    if (rule.parts && isNode(value)) {
      // A style that is made with arguments, such as `bordered(alternatesRowBackgrounds:)`.
      const { parts, ...named } = rule;
      return read(named, value.type) && Object.entries(value.arguments ?? {}).every(([name, one]) => own(parts, name) && read(parts[name], one));
    }
    if (rule.kind) found.kind = rule.kind;
    // A constant can choose the kind, the variant or both.
    const kind = rule.kindWhen && (isText(rule.kindWhen) ? value !== null && value !== false && rule.kindWhen : wordOf(rule.kindWhen, value));
    if (kind) found.kind = kind;
    // A constant can say a number beside its variant.
    const beside = rule.variant && rule.numberWhen && wordOf(rule.numberWhen, value);
    if (beside) numbers[beside] = 1;
    if (rule.hides) {
      const slots = wordOf(rule.hides, value);
      if (slots === undefined) return false;
      hidden.push(...[slots ?? []].flat());
    }
    if (rule.slot) {
      if (value === null) return true;
      if (!isContent(value)) return false;
      if (rule.state) found.state.add(rule.state);
      put(rule.slot, value);
    } else if (rule.state) {
      if (typeof value !== "boolean") return false;
      if (value === (rule.when ?? true)) found.state.add(rule.state);
    } else if (rule.present) {
      if (value === null) found.state.add(rule.present);
    } else if (rule.states) {
      const state = wordOf(rule.states, value);
      if (state === undefined) return false;
      if (state) found.state.add(state);
    } else if (rule.number) {
      if (!Number.isFinite(value)) return false;
      numbers[rule.number] = value;
    } else if (Array.isArray(rule.numberWhen)) {
      if (value === rule.numberWhen[1]) numbers[rule.numberWhen[0]] = 1;
    } else if (rule.numberWhen && !rule.variant) {
      const number = wordOf(rule.numberWhen, value);
      if (number === undefined) return false;
      if (number) numbers[number] = 1;
    } else if (rule.range) {
      const ends = endsOf(value);
      if (!Array.isArray(ends) || ends.length !== 2 || !ends.every(Number.isFinite)) return false;
      rule.range.forEach((name, index) => (numbers[name] = ends[index]));
    } else if (rule.named || rule.fields) {
      const found = numbersOf(rule, value);
      if (!found) return false;
      Object.assign(numbers, found);
    } else if (rule.usual) {
      // The numbers of a whole style, which each of them alone can replace.
      const found = numbersOf({ named: rule.usual }, value);
      if (!found) return false;
      for (const [name, number] of Object.entries(found)) numbers[name] ??= number;
    } else if (rule.variant) {
      const names = [value].flat().map((name) => wordOf(rule.variant, name));
      if (names.includes(undefined) && !rule.others) return Boolean(kind);
      found.variant = names.findLast(Boolean) ?? found.variant;
    } else if (rule.variantWhen) {
      if (value === true) found.variant = rule.variantWhen;
    } else if (rule.size) {
      const size = wordOf(rule.size, value);
      if (size === undefined) return false;
      found.size = size ?? found.size;
    } else if (Object.hasOwn(rule, "action")) {
      if (!isText(value)) return false;
      const control = { kind: "button", look: binding.look, ...(rule.action ? { variant: rule.action } : {}) };
      if (value) put("actions", { control, content: [value] });
    } else if (kind === undefined && rule.kindWhen) return false;
    return true;
  };

  for (const [name, value] of kindFirst(given, binding.arguments)) {
    const special = binding.arguments && Object.hasOwn(binding.arguments, name);
    const rule = special ? binding.arguments[name] : own(binding.shared, name);
    if (rule === null) continue;
    if (rule === undefined || !read(rule, value)) unresolved.push(name);
  }
  const absent = Object.entries(binding.absent ?? {}).filter(([name]) => !Object.hasOwn(given, name));
  for (const [, rule] of absent) {
    if (rule.kind) found.kind = rule.kind;
    if (rule.variant) found.variant ??= rule.variant;
    if (rule.state) found.state.add(rule.state);
    if (rule.number) numbers[rule.number] = 1;
  }

  const control = { kind: found.kind, look: binding.look };
  if (found.variant) control.variant = found.variant;
  if (found.size) control.size = found.size;
  if (found.state.size) control.state = [...found.state].sort(byStateOrder);
  if (Object.keys(numbers).length)
    control.numbers = Object.fromEntries(Object.entries(numbers).sort(([a], [b]) => (a < b ? -1 : 1)));
  return { control, slots, hidden, unresolved };
}

const STATES = ["disabled", "checked", "mixed", "selected", "hovered", "pressed", "focused", "expanded", "error", "indeterminate", "inactive"];
const byStateOrder = (a, b) => STATES.indexOf(a) - STATES.indexOf(b);

/** The control of an entry that is an object, not a widget. `inside` names another kind for one
 * that stands in a certain control, and `follows` the variants of that control that it has too. */
function entryControl({ inside = {}, follows = [], ...control }, parent) {
  const { kind, variant } = parent.shown ?? {};
  return { ...control, kind: own(inside, kind) ?? control.kind, ...(follows.includes(variant) && { variant }) };
}

// A control with the states and numbers that its content decided.
function withFacts(control, ...found) {
  const state = new Set([...(control.state ?? []), ...found.flatMap(({ states }) => states)]);
  const numbers = Object.assign({}, control.numbers, ...found.map((one) => one.numbers));
  const variant = found.map((one) => one.variant).find(Boolean);
  return {
    ...control,
    ...(variant ? { variant } : {}),
    ...(state.size ? { state: [...state].sort(byStateOrder) } : {}),
    ...(Object.keys(numbers).length ? { numbers } : {}),
  };
}

/** The arguments that hold one value of a calendar. */
const argumentsFor = (platform, type, kind, value) => {
  const { exact, any } = contentRules(platform, type, kind);
  return Object.entries({ ...any, ...exact }).filter(([, rule]) => rule?.calendar === value).map(([name]) => name);
};

// What the date arguments of a control show. A text the application gives for a slot stays.
// `$calendar` of a class says what it shows without the application's word.
function withCalendar(control, { platform, type, speaker, environment: { today } = {} }, filled, ...found) {
  const given = Object.assign({}, ...found.map(({ calendar }) => calendar));
  if (!Object.keys(given).length) return control;
  const usual = contentRules(platform, type).exact?.$calendar;
  const shown = calendarOf({ platform, look: control.look, kind: control.kind, variant: control.variant }, { ...speaker.dates([control.look, control.kind]), ...(today && calendarParts("today", today)), ...usual, ...given });
  if (!shown) return;
  // Code of the app that was not run for every day on show.
  for (const name of (shown.open ?? []).flatMap((value) => argumentsFor(platform, type, control.kind, value))) for (const list of [found[0].unresolved, found[0].uncalled]) list.push(name);
  // The dialogs of Flutter that open with a field select the date in it.
  if (shown.selected && !filled.text?.length) found[0].selected ??= shown.selected;
  for (const [slot, items] of Object.entries(shown.slots)) if (!filled[slot]?.length) filled[slot] = items;
  const { kind = control.kind, variant = control.variant } = shown;
  return { ...withFacts(control, { states: shown.states ?? [], numbers: shown.numbers }), kind, ...(variant ? { variant } : {}) };
}

/** The kind of control that a widget is. */
const kindIn = (platform, { control, type }) => control?.kind ?? contentRules(platform, type).exact?.$control?.kind ?? bindingFor(platform, type)?.kind;

/** The same with the style that the widget is given, which can make another control of it. */
function styledKind(platform, node) {
  const rules = Object.entries(bindingFor(platform, node.type)?.arguments ?? {}).filter(([name, rule]) => rule?.kindWhen && !isText(rule.kindWhen) && node.arguments?.[name] !== undefined);
  return rules.map(([name, { kindWhen }]) => wordOf(kindWhen, node.arguments[name])).find(Boolean) ?? kindIn(platform, node);
}

/** Whether what stands in a slot of a control is an icon: a symbol, or a widget around one. */
function iconIn({ slots = {} }, children) {
  const isIcon = (node) => node?.kind === "element" && (Boolean(node.symbol) || node.children?.some(isIcon) === true);
  return (slot) => (slots[slot] ?? []).some((id) => isIcon(children.find((child) => child.id === id)));
}

/** What goes into each slot, from everything that was read of a widget. */
function slotsOf(...found) {
  const filled = {};
  for (const { slots, replaced = new Set() } of found) {
    for (const slot of replaced) delete filled[slot];
    for (const [slot, items] of Object.entries(slots)) (filled[slot] ??= []).push(...items);
  }
  return filled;
}

/** The controls that a person writes a text into. */
const FIELDS = new Set(["text-field", "text-area", "number-field", "password-field", "search-field", "search-view", "autocomplete-field"]);

/** The control of a widget with all its facts, and what goes into each of its slots. */
function filledControl(node, read, own, rest) {
  let filled = slotsOf(read, own, rest);
  for (const [slot, items] of Object.entries(defaultContent(node))) if (!filled[slot]?.length) filled[slot] = items;
  for (const { first } of [own, rest]) if (first.length) (filled.content ??= []).unshift(...first);
  for (const slot of read.hidden ?? []) delete filled[slot];
  const { $dialog: dialog, $bar: bar, $offers: offers } = contentRules(node.platform, node.type).exact ?? {};
  if (dialog) filled = dialogSlots(filled, dialog, ({ type }) => bindingFor(node.platform, type)?.kind === "button");
  if (offers) Object.assign(own.numbers, offeredRoom(filled.content ?? [], offers, node.arguments ?? {}));
  // Pages in columns have no bar over all of them.
  if (bar && (!["page", "screen"].includes(bar) || read.control.kind === "navigation-bar")) {
    const arranged = barSlots(filled, bar, node.arguments ?? {});
    filled = arranged.slots;
    own.variant = arranged.variant ?? own.variant;
    Object.assign(own.numbers, arranged.numbers);
    rest.unresolved.push(...(arranged.unread ?? []));
  }
  // What the widget around it says comes after what it says itself.
  const { numbers, variant, states = [] } = node.gives ?? {};
  const here = statesAt(node.environment, changeRules(node.platform).environment, { kind: read.control.kind, variant: read.control.variant ?? own.variant ?? rest.variant });
  const facts = withFacts(read.control, { states: [...states, ...here], numbers }, own, rest, { states: [], variant: read.control.variant ?? variant });
  const dated = withCalendar(facts, node, filled, own, rest);
  if (!dated) rest.unresolved.push(...Object.keys({ ...own.calendar, ...rest.calendar }));
  const banded = withWheelBands(dated ?? facts, filled, own.bands);
  if (!banded) own.unresolved.push("selectionOverlayBuilder");
  const { control, slots: wheeled } = banded ?? { control: dated ?? facts, slots: filled };
  filled = wheeled;
  filled = withLastLetter(filled, own.lastShows ?? rest.lastShows);
  // A field with an empty text is an empty field: its placeholder shows, and its label rests in it.
  if (FIELDS.has(read.control.kind) && filled.text?.every((item) => item === "")) delete filled.text;
  if (filled.content) filled.content = withSelected(filled.content, own.select ?? rest.select, ({ type }) => bindingFor(node.platform, type)?.kind);
  filled = withWords(filled, control, node.speaker, changeRules(node.platform).words);
  return { control: withThemeColors(control, node.theme), slots: Object.entries(filled).sort(([a], [b]) => (a < b ? -1 : 1)) };
}

/** A tree of widget facts as a source-model node. `convert` turns the style facts of one
 * widget into its declarations. A child is a text or another widget of the same platform. */
export const controlTree = (root, convert) => controlScreen(root, convert).node;

/** The same with what the state of the screen says beside its tree: the selected text
 * (`textSelection`), when there is any. */
export function controlScreen(root, convert) {
  const screen = {};
  const rootId = root?.id ?? "root";
  const build = (written, id, parent) => {
    const nameOf = (type, names) => nameIn(parent.platform, type, names);
    const child = withLayout(changeRules(parent.platform).layouts, standIn(changeRules(parent.platform).replacedBy, written, nameOf), nameOf);
    const one = isText(child) ? asCall(changeRules(parent.platform).contentColors, child, parent.texts) : child;
    const item = isText(one) ? one : besideTarget(withWindow(parent.platform, one), changeRules(parent.platform).tooltips);
    const location = item.location ?? parent.location;
    if (isText(item)) return { kind: "text", id, parts: [{ kind: "literal", value: item }], location };
    const opened = asWindow(changeRules(parent.platform).windows, item, parent, { isRoot: id === rootId });
    if (opened) return build(opened, id, parent);
    const theme = tintAt(parent.platform, item, parent.theme);
    const rules = changeRules(parent.platform);
    const still = withCounter(rules.fieldCounter, withCurrentTab(rules.tabPages, withStoppedValues(rules.animations, item), nameOf), nameOf);
    const routed = withRoute(rules.routeBars, still, nameOf);
    const spoken = withLanguage({ platform: parent.platform, apple: parent.apple, theme, ...routed, location }, parent.environment, rules.words);
    const placed = { ...atPlace(spoken, parent.environment, rules.environment), speaker: undefined };
    placed.speaker = speakerAt(placed.environment, screen, rules.words);
    const whole = withParts(placed.speaker.complete(withImpliedParts(rules.routeBars, withDeviceParts(rules, placed), nameOf)), (one) => styledKind(parent.platform, one));
    const rested = withScrim(rules.windows, withPeekingSheet(rules.windows, withButtonOrder(rules.windows, withOverflow(rules.overflow, withMovedDrawer(rules.drawers, withRestingCarousel(rules.carousels, withModelRows(rules.modelLists, whole)), placed.environment?.density)))), theme);
    const complete = withAnchor(rules.windows, rested, { isControl: kindIn(parent.platform, rested) !== undefined });
    const colored = withContentColors(rules.contentColors, withInlineContent(rules.inlineContent, withStart(rules.lazyItems, withMovedBar(rules.movedBars, complete)), nameOf), { around: parent.texts, nameOf });
    const { node, look: iconLook } = withIcons(rules.icons, colored.node, parent.icons, nameOf);
    // What the class itself says about an argument comes first, then the control, then what
    // the argument means on any widget of the platform.
    const kind = kindIn(node.platform, node);
    const named = { ...node, kind, arguments: namedArguments({ ...node, kind }) };
    const own = readContent(named, (_, exact) => exact);
    const drawn = own.symbol ?? own.image;
    const given = node.control ?? (own.control && entryControl(own.control, parent));
    const read = given
      ? { control: { look: own.control?.look ?? parent.look ?? lookOf(node.platform), ...given }, slots: node.slots ?? {}, unresolved: Object.keys(own.rest) }
      : drawn
        ? undefined
        : readControl({ ...named, arguments: own.rest });
    const others = read ? Object.fromEntries(read.unresolved.map((name) => [name, own.rest[name]])) : own.rest;
    const rest = readContent({ ...named, arguments: others, kind: read?.control.kind }, (_, exact) => !exact);
    const from = { syntax: "inline", text: node.type ?? node.control?.kind ?? "", location };
    const facts = [...factsOfOuter(node.platform, node.type, node.facts ?? []), ...factsInside({ ...node, kind })].filter((fact) => !own.handed.includes(fact));
    const { rest: general, told, numbers: sizes = {} } = read ? splitFacts({ ...read.control, platform: node.platform }, facts) : { rest: facts, told: [] };
    if (Object.keys(sizes).length) read.control = { ...read.control, numbers: { ...read.control.numbers, ...sizes } };
    const { style: declared = [], unresolvedStyle = [], parts: dressed = [] } = general.length ? convert(general, undefined, rules.styleOptions) : {};
    // The platform's own default comes first, then what stands around the widget makes of it, so
    // that a declaration of the widget wins.
    const lastLetter = (own.lastShows ?? rest.lastShows) ? [["textMask", "none"]] : [];
    const style = [...declarations([...own.style, ...(node.declares ?? []), ...rest.style, ...lastLetter], from), ...declared];
    const element = { kind: "element", id, tag: node.type ?? node.control.kind, location };
    if (own.symbol) element.symbol = own.symbol;
    if (own.symbol && iconLook) element.control = withThemeColors({ kind: "theme-icon", look: iconLook }, node.theme);
    if (own.particles) element.particles = own.particles;
    if (own.image) {
      element.role = "image";
      element.props = { src: { kind: "literal", value: own.image } };
    }
    node.texts = colored.texts;
    node.look = read?.control.look ?? parent.look;
    node.shown = read?.control;
    const children = [];
    const iconsIn = (control, slot) => iconsInside(rules.icons, node, parent.icons, { control, slot, nameOf, location });
    // The names that the source gives the views beside each other.
    const names = new Map();
    const add = (child) => {
      const built = build(child, `${id}.${children.length}`, node);
      children.push(built);
      if (child.id !== undefined) names.set(child.id, built.id);
      return built.id;
    };
    if (read) {
      const { control, slots } = filledControl(node, read, own, rest);
      const slotted = {};
      for (const [slot, content] of slots) {
        node.icons = iconsIn(control, slot);
        const ids = content.map(add);
        if (slot !== "content") slotted[slot] = ids;
      }
      element.control = Object.keys(slotted).length ? { ...control, slots: slotted } : control;
    }
    // A widget that is no control shows its content as children, and has no other place.
    const { content: held = [], ...places } = read ? {} : slotsOf(own, rest);
    for (const slot of Object.keys(places)) unresolvedStyle.push({ ...from, reason: `The ${slot} of ${node.type} has no control to show it` });
    const what = read ? "a known part of the control" : "converted";
    for (const name of node.unread ?? []) unresolvedStyle.push({ ...from, reason: `What ${name} does to ${node.type} is not converted` });
    for (const reason of [...own.missing, ...rest.missing]) unresolvedStyle.push({ ...from, reason });
    const uncalled = [...own.uncalled, ...rest.uncalled];
    for (const name of [...own.unresolved, ...rest.unresolved, ...Object.keys(rest.rest)])
      unresolvedStyle.push({ ...from, reason: uncalled.includes(name) ? `What the code in ${name} of ${node.type} returns is not known` : `The argument ${name} of ${node.type} is not ${what}` });
    const unknown = node.unknown ?? withoutResult(node, (type) => kind !== undefined || contentRules(node.platform, type).exact !== undefined);
    if (unknown) unresolvedStyle.push({ ...from, reason: unknown });
    const inside = withLazyItems(rules.lazyItems, node, [...withBetween(node, own.children), ...rest.children, ...held, ...(node.content ?? []), ...(node.children ?? [])], { nameOf, location, style });
    style.push(...startPadding(node, rules.lazyItems, style), ...declarations(slidDeclarations(node, style), from));
    // A group outside a control can still say which of its members is on.
    if (!read) inside.splice(0, inside.length, ...withSelected(inside, own.select, ({ type }) => bindingFor(node.platform, type)?.kind));
    node.icons = iconsIn(read?.control, "content");
    for (const child of inside.length || read ? inside : (defaultContent(node).content ?? [])) add(child);
    const styled = read && { platform: node.platform, kind: read.control.kind, variant: read.control.variant, states: element.control.state, numbers: element.control.numbers, facts: told.length ? facts : general, isIcon: iconIn(element.control, children) };
    const partial = styled && controlParts(styled, convert);
    if (partial?.parts.length) element.control = { ...element.control, parts: partial.parts };
    if (partial) dressItems(styled, children, convert);
    const reported = partial ? [...dressed.filter(({ on }) => !on), ...partial.open] : dressed;
    const shown = shownParts(read ? reported : withChildParts(dressed, children), element.tag, element.control);
    style.push(...shown.style);
    unresolvedStyle.push(...shown.unresolvedStyle);
    if (style.length) element.style = style;
    withModelNames(children, names);
    withoutLimit(children, style, from);
    if (children.length) element.children = children;
    const selected = own.selected ?? rest.selected;
    const reason = selected && selectIn(screen, element, selected);
    if (reason) unresolvedStyle.push({ ...from, reason });
    if (unresolvedStyle.length) element.unresolvedStyle = unresolvedStyle;
    return element;
  };
  if (!root?.location) throw new Error("A widget tree needs a source location");
  const kindOf = ({ type }) => bindingFor(root.platform, type)?.kind;
  const compose = (node) => {
    const { platform } = root;
    const inner = factsOfInner(platform, node.type, node.facts);
    return composedArguments({ ...node, platform }, inner);
  };
  const ready = themed(settled(root, changeRules(root.platform), kindOf), themeRules(root.platform), {
    compose,
    nameOf: (type, rules) => nameIn(root.platform, type, rules),
    colors: colorReaders(root.platform),
  });
  const icons = usualIcons(changeRules(root.platform).icons);
  return { node: build(withOwnConstraints(ready), rootId, { ...root, icons }), ...screen };
}
