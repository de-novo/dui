// What a native widget shows besides its style: texts, pictures, icons and child widgets.
// rules/input/content.v1.json says for each argument where it goes. A platform control
// takes its own arguments first (controls.mjs); this module reads the rest.
import { plan as controlPlan } from "./control-resolution.mjs";
import { contentRules } from "./content.mts";
import { returned } from "./callback-results.mjs";
import { ACTIONS, partOf } from "./content-actions.mjs";
import { Missing } from "./missing-fact.mjs";
import { contentPlan } from "./widgets.mts";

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
export function readContent(node, pass = "all", plan = contentPlan(node, pass)) {
  const { platform, type, arguments: given = {}, kind, apple, speaker, facts = [] } = node;
  const found = { children: [], style: [], unresolved: [], rest: {}, slots: {}, states: [], numbers: {}, calendar: {}, first: [], uncalled: [], missing: [], replaced: new Set(), handed: [] };
  const { exact = {}, any } = contentRules(platform, type, kind);
  for (const [name, own] of plan.actions) {
    const rule = (own ? exact : any)[name];
    const value = valueIn(rule, given, name);
    if (value === undefined) found.uncalled.push(name);
    const action = Object.keys(ACTIONS).find((key) => Object.hasOwn(rule, key));
    if (value === undefined || !acted(found, ACTIONS[action], value, { platform, name, rule, given, apple, speaker, facts, read: readContent })) found.unresolved.push(name);
  }
  if (found.pick !== undefined) found.children = found.pick === null ? [] : found.children.slice(found.pick, found.pick + 1);
  found.rest = Object.fromEntries(plan.rest.map((name) => [name, given[name]]));
  // An entry of a menu or a tab bar is an object, not a widget, but it draws a control.
  if (exact.$control) found.control = exact.$control;
  // Only once, under what the arguments say, when a widget is read in two parts.
  if (pass !== "shared") found.style.unshift(...Object.entries(exact.$style ?? {}));
  return found;
}

/** What a class shows by itself where the application puts nothing, such as the icon of a
 * close button: content by slot. */
export const defaultContent = ({ platform, type }) => contentRules(platform, type).exact?.$content ?? {};

/** The items of a control with the selected one marked: with the argument its own class has
 * for that, or as the part the rule names. `kindOf` says what kind of control an item is. */
export function withSelected(items, select, kindOf) {
  if (!select) return items;
  const { rule, is } = select;
  // The state of the chosen one.
  const { on = "selected" } = rule;
  return items.map((item, index) => {
    const part = !!rule.item && !item.control;
    const same = part && kindOf(item) === rule.item;
    const chosen = !!is(item, index);
    // An unchosen value may be missing. Its control is not read unless
    // we need to wrap it or apply a state.
    const control = !part && chosen && !!item.control;
    const mark = controlPlan("mark", { part, same, control, node: !part && chosen && !control && isNode(item), chosen });
    if (mark === "wrap") return partOf(item, rule.item, chosen ? [on] : []);
    if (mark === "give") return { ...item, gives: { ...item.gives, states: [...(item.gives?.states ?? []), on] } };
    if (mark === "control") return { ...item, control: { ...item.control, state: [...(item.control.state ?? []), on] } };
    return mark === "argument" ? { ...item, arguments: { ...item.arguments, ...rule.more, [rule.select]: rule.to ?? true } } : item;
  });
}
