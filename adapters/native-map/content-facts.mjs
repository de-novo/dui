// What a native widget shows besides its style: texts, pictures, icons and child widgets.
// rules/input/content.v1.json says for each argument where it goes. A platform control
// takes its own arguments first (controls.mjs); this module reads the rest.
import { readFileSync } from "node:fs";
import { iconSymbol } from "./icon-names.mjs";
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
  children(found, value) {
    const items = list(value);
    if (!items) return false;
    found.children.push(...items);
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
  // The item of the control that is selected: by its place or by its value.
  select(found, value, { rule }) {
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
    const items = Object.entries(value).map(([key, item]) =>
      partOf(item, rule.item, key === String(given[rule.entries]) ? ["selected"] : []),
    );
    put(found, "content", items);
  },
  // A closed list shows the item that is chosen, by its value or its place.
  chosen(found, value, { rule, given }) {
    const wanted = given[rule.chosen];
    if (wanted === undefined || wanted === null) return;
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
  const found = { children: [], style: [], unresolved: [], rest: {}, slots: {}, states: [], numbers: {}, replaced: new Set() };
  const { exact = {}, any } = contentRules(platform, type, kind);
  const rules = { ...any, ...exact };
  const read = new Set();
  // In the order of the rules, which is the order on screen, not that of the source.
  for (const name of [...Object.keys(exact), ...Object.keys(any)]) {
    if (read.has(name) || !Object.hasOwn(given, name) || !taken(name, Object.hasOwn(exact, name))) continue;
    read.add(name);
    const rule = rules[name];
    if (rule === null) continue;
    // Drawn only when another argument has this value.
    const valueOf = (key) => (Object.hasOwn(given, key) ? given[key] : own(rule.default, key));
    if (rule.when && Object.entries(rule.when).some(([key, value]) => valueOf(key) !== value))
      continue;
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

/** The arguments under the names the control table reads: the unlabelled title of a SwiftUI
 * control is its label, and the name of an icon becomes the widget that draws it. */
export function namedArguments({ platform, type, arguments: given = {} }) {
  const { exact, any } = contentRules(platform, type);
  const output = {};
  for (const [name, value] of Object.entries(given)) {
    const rule = own(exact, name) ?? own(any, name);
    // An object that holds arguments of the widget itself, such as an input decoration.
    if (rule?.spread && isNode(value)) {
      Object.assign(output, namedArguments({ platform, type, arguments: value.arguments }), output);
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

const LENGTHS = new Set(["fontSize", "width", "height"]);
/** `[property, value]` pairs as declarations of the widget. */
export const declarations = (pairs, from) =>
  pairs.map(([property, value]) => {
    const kind = LENGTHS.has(property) ? "length" : typeof value === "number" ? "number" : "keyword";
    return { property, value: { kind, value, ...(kind === "length" ? { unit: "px" } : {}) }, from };
  });
