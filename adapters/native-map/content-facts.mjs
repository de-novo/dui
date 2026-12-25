// What a native widget shows besides its style: texts, pictures, icons and child widgets.
// rules/input/content.v1.json says for each argument where it goes. A platform control
// takes its own arguments first (controls.mjs); this module reads the rest.
import { returned } from "./callback-results.mjs";
import { ACTIONS, partOf } from "./content-actions.mjs";
import { contentRules } from "./content-rules.mjs";
import { Missing } from "./missing-fact.mjs";
import { isNaming } from "./named-arguments.mjs";
import { holds } from "./rule-conditions.mjs";

const isText = (value) => typeof value === "string";
const isNode = (value) => !!value && typeof value === "object" && isText(value.type);

/** The value of an argument. Of code of the app (`code`) it is what that returned, for as many items
 * as the argument `count` says. */
function valueIn({ code, count }, given, name) {
  if (!code) return given[name];
  const result = returned(given[name]);
  return Array.isArray(result) && Number.isInteger(given[count]) ? result.slice(0, given[count]) : result;
}

/** Whether an action could read its value. One that says what it lacks leaves its own reason. */
function acted(found, action, value, context) {
  try {
    return action(found, value, context) !== false;
  } catch (error) {
    if (!(error instanceof Missing)) throw error;
    return found.missing.push(error.message) > 0;
  }
}

/** The content of a widget, from the arguments its class explains. `rest` holds the others. */
export function readContent({ platform, type, arguments: given = {}, kind, apple, speaker, facts = [] }, taken = () => true) {
  const found = { children: [], style: [], unresolved: [], rest: {}, slots: {}, states: [], numbers: {}, calendar: {}, first: [], uncalled: [], missing: [], replaced: new Set(), handed: [] };
  const { exact: named = {}, any: shared } = contentRules(platform, type, kind);
  // A rule that only gives another name has done its work (`namedArguments`).
  const read = (rules) => Object.fromEntries(Object.entries(rules).filter(([, rule]) => !isNaming(rule)));
  const [exact, any] = [read(named), read(shared)];
  const rules = { ...any, ...exact };
  const seen = new Set();
  // In the order of the rules, which is the order on screen, not that of the source.
  for (const name of [...Object.keys(exact), ...Object.keys(any)]) {
    if (seen.has(name) || !Object.hasOwn(given, name) || !taken(name, Object.hasOwn(exact, name))) continue;
    seen.add(name);
    const rule = rules[name];
    if (rule === null) continue;
    if (!holds(rule, given)) continue;
    const value = valueIn(rule, given, name);
    if (value === undefined) found.uncalled.push(name);
    const action = Object.keys(ACTIONS).find((key) => Object.hasOwn(rule, key));
    if (value === undefined || !acted(found, ACTIONS[action], value, { platform, rule, given, apple, speaker, facts, read: readContent })) found.unresolved.push(name);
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
export function withBetween({ platform, type, arguments: given = {} }, children) {
  const { $between, $given } = contentRules(platform, type).exact ?? {};
  // `by`: what an argument of the widget says about the thing between, as a mark of it.
  const { by = {}, ...between } = $between ?? {};
  const said = { ...$given, ...given };
  for (const [name, marks] of Object.entries(by)) {
    const [field, word] = marks[said[name]]?.split(" ") ?? [];
    if (field === "variant") between.variant = word;
    if (field === "number") between.numbers = { ...between.numbers, [word]: 1 };
  }
  return $between ? children.flatMap((child, index) => (index ? [{ control: between }, child] : [child])) : children;
}

/** The items of a control with the selected one marked: with the argument its own class has
 * for that, or as the part the rule names. `kindOf` says what kind of control an item is. */
export function withSelected(items, select, kindOf) {
  if (!select) return items;
  const { rule, is } = select;
  // The state of the chosen one.
  const { on = "selected" } = rule;
  return items.map((item, index) => {
    if (rule.item && !item.control && kindOf(item) !== rule.item) return partOf(item, rule.item, is(item, index) ? [on] : []);
    if (!is(item, index)) return item;
    if (rule.item && !item.control) return { ...item, gives: { ...item.gives, states: [...(item.gives?.states ?? []), on] } };
    if (item.control) return { ...item, control: { ...item.control, state: [...(item.control.state ?? []), on] } };
    return isNode(item) ? { ...item, arguments: { ...item.arguments, ...rule.more, [rule.select]: rule.to ?? true } } : item;
  });
}

const LENGTHS = new Set(["fontSize", "width", "height", "top", "right", "bottom", "left", "minWidth", "minHeight", "maxWidth", "maxHeight", "gap", "paddingTop", "paddingBottom", "paddingStart", "paddingEnd", "marginTop", "marginBottom", "marginStart", "marginEnd", "marginLeft", "marginRight", "flexBasis", "borderRadius", "minInteractiveSize"]);
function valueOf(property, value) {
  if (typeof value === "object") return value;
  const percent = isText(value) && value.endsWith("%");
  if (!LENGTHS.has(property) || (isText(value) && !percent)) return { kind: typeof value === "number" ? "number" : "keyword", value };
  return { kind: "length", value: percent ? parseFloat(value) : value, unit: percent ? "percent" : "px" };
}
/** `[property, value]` pairs as declarations of the widget. */
export const declarations = (pairs, from) => pairs.map(([property, value]) => ({ property, value: valueOf(property, value), from }));
