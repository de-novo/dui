// Turns the facts of a platform widget into the `control` of a source-model element. The
// table rules/controls/bindings.v1.json says which class is which control and what its
// arguments mean; the look tables next to it say what the control looks like.
import { bindingFor, changeRules, contentRules, lookOf, nameIn, themeRules } from "./content.mts";
import { tintAt } from "./app-tint.mjs";
import { withModelNames, withOwnConstraints } from "./auto-layout-tree.mjs";
import { barSlots } from "./bar-items.mjs";
import { calendarOf, calendarParts } from "./calendar-values.mjs";
import { settled } from "./widget-changes.mjs";
import { withCurrentTab } from "./current-tab.mjs";
import { withCounter } from "./field-counter.mjs";
import { asCall, withContentColors } from "./content-colors.mjs";
import { withDeviceParts } from "./device-parts.mjs";
import { iconsInside, usualIcons, withIcons } from "./icon-theme.mjs";
import { withWindow } from "./opened-windows.mjs";
import { defaultContent, readContent, withSelected } from "./content-facts.mjs";
import { composedArguments } from "./composed-widgets.mjs";
import { themed } from "./theme-arguments.mjs";
import { colorReaders, withThemeColors } from "./theme-colors.mjs";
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
import { shownParts, withChildParts, controlParts, factsOfInner, factsOfOuter, splitFacts } from "./parts.mts";
import { atPlace, statesAt, declarations, dialogSlots, offeredRoom, withLastLetter, entryControl, prepare, readControl, styled, withBetween, withFacts } from "./widgets.mts";
import { withStoppedValues } from "./stopped-animations.mjs";
import { withParts } from "./table-parts.mjs";
import { selectIn } from "./text-selection.mjs";
import { besideTarget } from "./tooltips.mjs";

export { bindingFor, readControl };

const isText = (value) => typeof value === "string";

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
const styledKind = (platform, node) => styled(platform, node) ?? kindIn(platform, node);

/** Whether what stands in a slot of a control is an icon: a symbol, or a widget around one. */
function iconIn({ slots = {} }, children) {
  const isIcon = (node) => node?.kind === "element" && (Boolean(node.symbol) || node.children?.some(isIcon) === true);
  return Object.keys(slots).filter((slot) => slots[slot].some((id) => isIcon(children.find((child) => child.id === id))));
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
  if (dialog) filled = dialogSlots(filled, dialog, node.platform);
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
  const here = statesAt(node.environment, node.platform, { kind: read.control.kind, variant: read.control.variant ?? own.variant ?? rest.variant });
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
    const placed = { ...atPlace(spoken, parent.environment, parent.platform), speaker: undefined };
    placed.speaker = speakerAt(placed.environment, screen, rules.words);
    const whole = withParts(placed.speaker.complete(withImpliedParts(rules.routeBars, withDeviceParts(rules, placed), nameOf)), (one) => styledKind(parent.platform, one));
    const rested = withScrim(rules.windows, withPeekingSheet(rules.windows, withButtonOrder(rules.windows, withOverflow(rules.overflow, withMovedDrawer(rules.drawers, withRestingCarousel(rules.carousels, withModelRows(rules.modelLists, whole)), placed.environment?.density)))), theme);
    const complete = withAnchor(rules.windows, rested, { isControl: kindIn(parent.platform, rested) !== undefined });
    const colored = withContentColors(rules.contentColors, withInlineContent(rules.inlineContent, withStart(rules.lazyItems, withMovedBar(rules.movedBars, complete)), nameOf), { around: parent.texts, nameOf });
    const { node, look: iconLook } = withIcons(rules.icons, colored.node, parent.icons, nameOf);
    // What the class itself says about an argument comes first, then the control, then what
    // the argument means on any widget of the platform.
    const kind = kindIn(node.platform, node);
    const prepared = prepare({ ...node, kind });
    const named = { ...node, kind, arguments: prepared.arguments };
    const own = readContent(named, "class", prepared.class);
    const drawn = own.symbol ?? own.image;
    const given = node.control ?? (own.control && entryControl(own.control, parent));
    const read = given
      ? { control: { look: own.control?.look ?? parent.look ?? lookOf(node.platform), ...given }, slots: node.slots ?? {}, unresolved: Object.keys(own.rest) }
      : drawn
        ? undefined
        : prepared.read ?? undefined;
    const others = read ? Object.fromEntries(read.unresolved.map((name) => [name, own.rest[name]])) : own.rest;
    const rest = readContent({ ...named, arguments: others, kind: read?.control.kind }, "shared", given || drawn ? undefined : prepared.shared);
    const from = { syntax: "inline", text: node.type ?? node.control?.kind ?? "", location };
    const facts = [...factsOfOuter(node.platform, node.type, node.facts ?? []), ...prepared.inside].filter((fact) => !own.handed.includes(fact));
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
    const inside = withLazyItems(rules.lazyItems, node, [...withBetween(prepared.between, own.children), ...rest.children, ...held, ...(node.content ?? []), ...(node.children ?? [])], { nameOf, location, style });
    style.push(...startPadding(node, rules.lazyItems, style), ...declarations(slidDeclarations(node, style), from));
    // A group outside a control can still say which of its members is on.
    if (!read) inside.splice(0, inside.length, ...withSelected(inside, own.select, ({ type }) => bindingFor(node.platform, type)?.kind));
    node.icons = iconsIn(read?.control, "content");
    for (const child of inside.length || read ? inside : (defaultContent(node).content ?? [])) add(child);
    const styled = read && { platform: node.platform, kind: read.control.kind, variant: read.control.variant, states: element.control.state, numbers: element.control.numbers, facts: told.length ? facts : general, icons: iconIn(element.control, children) };
    const partial = styled && controlParts(styled, convert, children);
    if (partial?.parts.length) element.control = { ...element.control, parts: partial.parts };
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
