// What a native widget shows besides its style: texts, pictures, icons and child widgets.
// rules/input/content.v1.json says for each argument where it goes. A platform control
// takes its own arguments first (controls.mjs); this module reads the rest.
import { readFileSync } from "node:fs";
import { acceleratorKeys } from "./accelerators.mjs";
import { calendarParts, isCalendarValue } from "./calendar-values.mjs";
import { iconSymbol } from "./icon-names.mjs";
import { isAnchored, overlay } from "./overlays.mjs";
import { particles } from "./particle-facts.mjs";

const { platforms } = JSON.parse(
  readFileSync(new URL("../../rules/input/content.v1.json", import.meta.url), "utf8"),
);
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isText = (value) => typeof value === "string";
const isNode = (value) => !!value && typeof value === "object" && isText(value.type);

/** The rules of a platform, with those of the platform it builds on. */
function tableOf(platform) {
  const table = own(platforms, platform);
  if (!table?.extends) return table;
  const base = tableOf(table.extends);
  return {
    prefixes: [...(table.prefixes ?? []), ...(base.prefixes ?? [])],
    types: { ...base.types, ...table.types, "*": { ...base.types["*"], ...table.types["*"] } },
    kinds: { ...base.kinds, ...table.kinds },
  };
}
const tables = new Map();
function table(platform) {
  if (!tables.has(platform)) tables.set(platform, tableOf(platform));
  return tables.get(platform);
}

/** The rules of one class, by its full name or its name in a known package, and those of
 * every class that is the same `kind` of control. */
export function contentRules(platform, type, kind) {
  const { types = {}, kinds = {}, prefixes = [] } = table(platform) ?? {};
  const bare = prefixes.filter((prefix) => type?.startsWith(prefix)).map((prefix) => type.slice(prefix.length));
  const full = [type, ...bare].flatMap((short) => prefixes.map((prefix) => prefix + short));
  const name = [type, ...bare, ...full].find((candidate) => own(types, candidate) && candidate !== "*");
  return { exact: own(types, name), any: { ...types["*"], ...own(kinds, kind) } };
}

/** The rule of one argument: `exact` when the class itself has it. */
export function contentRule(platform, type, argument, kind) {
  const { exact, any } = contentRules(platform, type, kind);
  const rule = own(exact, argument);
  return rule !== undefined ? { rule, exact: true } : { rule: own(any, argument), exact: false };
}

// A name with or without the type it belongs to: `Open` and `DrawerValue.Open`.
const isSame = (value, wanted) => value === wanted || (isText(value) && isText(wanted) && value.endsWith("." + wanted));
/** Whether the other arguments let this one show: `when` one has a value, `unless` one is there. */
function holds({ when = {}, unless, default: defaults }, given) {
  const valueOf = (key) => (Object.hasOwn(given, key) ? given[key] : own(defaults, key));
  return Object.entries(when).every(([key, value]) => isSame(valueOf(key), value)) && (!unless || valueOf(unless) == null);
}

const text = (value) => (typeof value === "number" ? String(value) : value);

function list(value) {
  const items = (Array.isArray(value) ? value : [value]).map(text).filter((item) => item !== null);
  return items.every((item) => isText(item) || isNode(item)) ? items : undefined;
}

// The value of a rule for this class: arguments that change how a name reads.
const optionsOf = (rule, given) =>
  Object.fromEntries(Object.entries(rule.options ?? {}).map(([option, argument]) => [option, given[argument]]));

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

const put = (found, slot, items) => (found.slots[slot] ??= []).push(...items);
// A part of a control that the platform makes itself, such as one segment. `controlTree`
// gives it the look of the control around it.
const partOf = (item, kind, state = []) => ({ control: { kind, ...(state.length ? { state } : {}) }, content: [item] });

const ACTIONS = {
  // Child widgets, or a text written as one.
  children(found, value, { rule }) {
    const items = list(value);
    if (!items) return false;
    found.children.push(...(rule.item ? items.map((item) => partOf(item, rule.item)) : items));
  },
  // Content over the screen or next to the widget, in a control of its own when `draws` says so.
  overlay(found, value, { rule }) {
    const items = value === null ? [] : list(value);
    if (!items) return false;
    if (!items.length) return;
    const held = rule.draws ? [{ control: { kind: rule.draws }, content: items }] : items;
    found.children.push(overlay(rule.overlay, held));
    if (isAnchored(rule.overlay)) found.style.push(["position", "relative"]);
  },
  // Several children in one object, such as a list delegate.
  inline(found, value, { platform }) {
    if (!isNode(value)) return ACTIONS.children(found, value);
    const inner = readContent({ platform, ...value });
    if (inner.unresolved.length || inner.symbol || inner.image) return false;
    found.children.push(...inner.children);
  },
  image(found, value, { platform }) {
    if (isNode(value)) {
      const inner = readContent({ platform, ...value });
      if (!inner.image && !inner.symbol) return false;
      Object.assign(found, { image: inner.image, symbol: inner.symbol });
      found.style.push(...inner.style);
      found.unresolved.push(...inner.unresolved);
    } else {
      if (!isText(value) || !value) return false;
      found.image = value;
    }
  },
  symbol(found, value, { platform, rule, given, apple }) {
    if (isNode(value)) return ACTIONS.image(found, value, { platform });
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
  number(found, value, { rule }) {
    if (!Number.isFinite(value)) return false;
    found.style.push([rule.number, value]);
  },
  // A named value of a style property.
  keyword(found, value, { rule }) {
    const keyword = own(rule.values, value);
    if (keyword === undefined) return false;
    found.style.push([rule.keyword, keyword]);
  },
  // A color of the widget itself, such as the one a color button holds.
  color(found, value, { rule }) {
    if (!isText(value) || !/^#[0-9a-f]{6}([0-9a-f]{2})?$/i.test(value)) return false;
    found.style.push([rule.color, { kind: "color", value: value.toLowerCase() }]);
  },
  // A number written as text, with as many decimals as another argument says.
  written(found, value, { rule, given }) {
    if (!Number.isFinite(value)) return false;
    put(found, rule.written, [value.toFixed(given[rule.decimals] ?? 0)]);
  },
  // The keys of a shortcut, one after the other.
  keys(found, value, { rule }) {
    const keys = acceleratorKeys(value);
    if (!keys) return false;
    put(found, rule.keys, keys);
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
  // Content in a named place of the control.
  slot(found, value, { rule }) {
    const items = value === null ? [] : list(value);
    if (!items) return false;
    if (rule.over) {
      found.replaced.add(rule.slot);
      found.slots[rule.slot] = [];
    }
    put(found, rule.slot, rule.item ? items.map((item) => partOf(item, rule.item)) : items);
  },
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
  // not, such as a close button, counts as one or none.
  amount(found, value, { rule }) {
    const number = typeof value === "boolean" ? Number(value) : value;
    if (!Number.isFinite(number)) return false;
    found.numbers[rule.amount] = number;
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
    if (value !== null && !Number.isInteger(value)) return false;
    found.select = { rule, is: (_, index) => index === value };
  },
  selectBy(found, value, { rule }) {
    const values = [value].flat();
    found.select = { rule: { select: rule.is }, is: (item) => values.includes(item.arguments?.[rule.selectBy]) };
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
    const wanted = given[rule.chosen] ?? (rule.first ? 0 : undefined);
    if (wanted === undefined) return;
    const items = (Array.isArray(value) ? value : value?.arguments?.strings) ?? [];
    const item = rule.at ? items[wanted] : items.find((candidate) => candidate?.arguments?.value === wanted);
    if (item === undefined) return false;
    const label = isText(item) ? item : rule.label.map((name) => item.arguments?.[name]).find((part) => part !== undefined);
    const shown = label === undefined ? undefined : list(label);
    if (!shown) return false;
    put(found, rule.into, shown);
  },
  // A row of a table, or a list of them. `cells` names the argument that holds the cells.
  rows(found, value, { platform, rule }) {
    if (!Array.isArray(value)) return false;
    const inside = (item, names) => names.map((name) => item?.arguments?.[name]).find((part) => part !== undefined);
    const rows = rule.cells ? value.map((row) => [inside(row, [rule.cells]) ?? [], row.arguments?.selected]) : [[value]];
    for (const [cells, selected] of rows) {
      const content = cells.map((cell) => (isText(cell) ? cell : inside(cell, rule.rows)));
      if (content.some((cell) => !isText(cell) && !isNode(cell))) return false;
      const control = { kind: "table-row", ...(rule.variant ? { variant: rule.variant } : {}), ...(selected ? { state: ["selected"] } : {}) };
      put(found, "content", [{ control, content, platform }]);
    }
  },
  particles(found, value, { given }) {
    const read = particles(given);
    if (!read) return false;
    found.particles = read.particles;
    found.unresolved.push(...read.unresolved);
  },
};

/** The content of a widget, from the arguments its class explains. `rest` holds the others. */
export function readContent({ platform, type, arguments: given = {}, kind, apple }, taken = () => true) {
  const found = { children: [], style: [], unresolved: [], rest: {}, slots: {}, states: [], numbers: {}, calendar: {}, replaced: new Set() };
  const { exact: named = {}, any } = contentRules(platform, type, kind);
  // A rule that only gives another name has done its work (`namedArguments`).
  const exact = Object.fromEntries(Object.entries(named).filter(([, rule]) => !rule?.as && !rule?.wrap && !rule?.spread));
  const rules = { ...any, ...exact };
  const read = new Set();
  // In the order of the rules, which is the order on screen, not that of the source.
  for (const name of [...Object.keys(exact), ...Object.keys(any)]) {
    if (read.has(name) || !Object.hasOwn(given, name) || !taken(name, Object.hasOwn(exact, name))) continue;
    read.add(name);
    const rule = rules[name];
    if (rule === null) continue;
    if (!holds(rule, given)) continue;
    const action = Object.keys(ACTIONS).find((key) => Object.hasOwn(rule, key));
    if (ACTIONS[action](found, given[name], { platform, rule, given, apple }) === false) found.unresolved.push(name);
  }
  if (found.pick !== undefined) found.children = found.pick === null ? [] : found.children.slice(found.pick, found.pick + 1);
  for (const [name, value] of Object.entries(given)) if (!read.has(name)) found.rest[name] = value;
  // An entry of a menu or a tab bar is an object, not a widget, but it draws a control.
  if (exact.$control) found.control = exact.$control;
  const base = Object.entries(exact.$style ?? {});
  found.style.unshift(...base);
  return found;
}

/** What a class shows by itself where the application puts nothing, such as the icon of a
 * close button: content by slot. */
export const defaultContent = ({ platform, type }) => contentRules(platform, type).exact?.$content ?? {};

/** The children of a class that puts something of its own between them, such as the handle
 * between two panes. */
export function withBetween({ platform, type }, children) {
  const between = contentRules(platform, type).exact?.$between;
  return between ? children.flatMap((child, index) => (index ? [{ control: between }, child] : [child])) : children;
}

/** The arguments under the names the control table reads: the unlabelled title of a SwiftUI
 * control is its label, and the name of an icon becomes the widget that draws it. */
export function namedArguments({ platform, type, arguments: given = {}, kind }) {
  const { exact, any } = contentRules(platform, type, kind);
  const output = {};
  for (const [name, value] of Object.entries(given)) {
    const rule = own(exact, name) ?? own(any, name);
    // An object that holds arguments of the widget itself, such as an input decoration. The
    // class of the object may have names of its own for them.
    if (rule?.spread && isNode(value)) {
      const inner = namedArguments({ platform, type: value.type, arguments: value.arguments });
      Object.assign(output, namedArguments({ platform, type, kind, arguments: inner }), output);
      continue;
    }
    if (!rule?.as && !rule?.wrap) {
      output[name] = value;
      continue;
    }
    const wrapped = rule.wrap && isText(value) ? { type: rule.wrap[0], arguments: { [rule.wrap[1]]: value } } : value;
    const target = rule.as ?? name;
    output[target] = Object.hasOwn(output, target) ? [output[target], wrapped].flat() : wrapped;
  }
  return output;
}

/** The items of a control with the selected one marked: with the argument its own class has
 * for that, or as the part the rule names. */
export function withSelected(items, select) {
  if (!select) return items;
  const { rule, is } = select;
  return items.map((item, index) => {
    if (rule.item && !item.control) return partOf(item, rule.item, is(item, index) ? ["selected"] : []);
    if (!is(item, index)) return item;
    if (item.control) return { ...item, control: { ...item.control, state: [...(item.control.state ?? []), "selected"] } };
    return isNode(item) ? { ...item, arguments: { ...item.arguments, [rule.select]: true } } : item;
  });
}

const LENGTHS = new Set(["fontSize", "width", "height", "top", "right", "bottom", "left"]);
function valueOf(property, value) {
  if (typeof value === "object") return value;
  if (!LENGTHS.has(property)) return { kind: typeof value === "number" ? "number" : "keyword", value };
  const percent = isText(value) && value.endsWith("%");
  return { kind: "length", value: percent ? parseFloat(value) : value, unit: percent ? "percent" : "px" };
}
/** `[property, value]` pairs as declarations of the widget. */
export const declarations = (pairs, from) => pairs.map(([property, value]) => ({ property, value: valueOf(property, value), from }));
