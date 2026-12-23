// What a native widget shows besides its style: texts, pictures, icons and child widgets.
// rules/input/content.v1.json says for each argument where it goes. A platform control
// takes its own arguments first (controls.mjs); this module reads the rest.
import { ACTIONS, partOf } from "./content-actions.mjs";
import { contentRules } from "./content-rules.mjs";
import { isNaming } from "./named-arguments.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isText = (value) => typeof value === "string";
const isNode = (value) => !!value && typeof value === "object" && isText(value.type);

// A name with or without the type it belongs to: `Open` and `DrawerValue.Open`.
const isSame = (value, wanted) => value === wanted || (isText(value) && isText(wanted) && value.endsWith("." + wanted));
/** Whether the other arguments let this one show: `when` one has a value, `any` of several has, `unless` one is
 * there, and not while one has a value that makes it `hidden`. */
function holds({ when = {}, any, hidden = {}, unless, default: defaults }, given) {
  const valueOf = (key) => (Object.hasOwn(given, key) ? given[key] : own(defaults, key));
  const has = ([key, value]) => isSame(valueOf(key), value);
  return Object.entries(when).every(has) && (!any || Object.entries(any).some(has)) && !Object.entries(hidden).some(has) && (!unless || valueOf(unless) == null);
}

/** The content of a widget, from the arguments its class explains. `rest` holds the others. */
export function readContent({ platform, type, arguments: given = {}, kind, apple }, taken = () => true) {
  const found = { children: [], style: [], unresolved: [], rest: {}, slots: {}, states: [], numbers: {}, calendar: {}, first: [], replaced: new Set() };
  const { exact: named = {}, any } = contentRules(platform, type, kind);
  // A rule that only gives another name has done its work (`namedArguments`).
  const exact = Object.fromEntries(Object.entries(named).filter(([, rule]) => !isNaming(rule)));
  const rules = { ...any, ...exact };
  const seen = new Set();
  // In the order of the rules, which is the order on screen, not that of the source.
  for (const name of [...Object.keys(exact), ...Object.keys(any)]) {
    if (seen.has(name) || !Object.hasOwn(given, name) || !taken(name, Object.hasOwn(exact, name))) continue;
    seen.add(name);
    const rule = rules[name];
    if (rule === null) continue;
    if (!holds(rule, given)) continue;
    const action = Object.keys(ACTIONS).find((key) => Object.hasOwn(rule, key));
    if (ACTIONS[action](found, given[name], { platform, rule, given, apple, read: readContent }) === false) found.unresolved.push(name);
  }
  if (found.pick !== undefined) found.children = found.pick === null ? [] : found.children.slice(found.pick, found.pick + 1);
  for (const [name, value] of Object.entries(given)) if (!seen.has(name)) found.rest[name] = value;
  // An entry of a menu or a tab bar is an object, not a widget, but it draws a control.
  if (exact.$control) found.control = exact.$control;
  // Only once, under what the arguments say, when a widget is read in two parts.
  if (taken("$style", true)) found.style.unshift(...Object.entries(exact.$style ?? {}));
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

/** The items of a control with the selected one marked: with the argument its own class has
 * for that, or as the part the rule names. */
export function withSelected(items, select) {
  if (!select) return items;
  const { rule, is } = select;
  return items.map((item, index) => {
    if (rule.item && !item.control) return partOf(item, rule.item, is(item, index) ? ["selected"] : []);
    if (!is(item, index)) return item;
    if (item.control) return { ...item, control: { ...item.control, state: [...(item.control.state ?? []), "selected"] } };
    return isNode(item) ? { ...item, arguments: { ...item.arguments, ...rule.more, [rule.select]: true } } : item;
  });
}

const LENGTHS = new Set(["fontSize", "width", "height", "top", "right", "bottom", "left", "minWidth", "minHeight", "gap"]);
function valueOf(property, value) {
  if (typeof value === "object") return value;
  if (!LENGTHS.has(property)) return { kind: typeof value === "number" ? "number" : "keyword", value };
  const percent = isText(value) && value.endsWith("%");
  return { kind: "length", value: percent ? parseFloat(value) : value, unit: percent ? "percent" : "px" };
}
/** `[property, value]` pairs as declarations of the widget. */
export const declarations = (pairs, from) => pairs.map(([property, value]) => ({ property, value: valueOf(property, value), from }));
