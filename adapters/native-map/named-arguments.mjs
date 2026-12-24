// The arguments of a widget under the names that the tables read. SwiftUI titles have no
// label, an icon is given by its name, and some arguments are an object that holds others.
import { contentRules } from "./content-rules.mjs";
import { holds } from "./rule-conditions.mjs";
import { shownStates } from "./shown-states.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isText = (value) => typeof value === "string";
const isNode = (value) => !!value && typeof value === "object" && isText(value.type);

// A rule that only gives an argument another name or form (`namedArguments`). One with `marks`
// too spreads an object and marks a word.
export const isNaming = (rule) => Boolean(rule?.as || rule?.wrap || (rule?.spread && !rule.marks) || rule?.joins || rule?.belongs);

// The arguments of an object that means something else by a name than the widget does.
const renamed = (given, names) => Object.fromEntries(Object.entries(given).map(([name, value]) => [own(names, name) ?? name, value]));

/** The arguments that still count: a builder of the app takes the place of the ones that its
 * rule names in `insteadOf`, such as those of the usual decoration. */
function counted(rules, given) {
  const replaced = Object.entries(given).flatMap(([name, value]) => (isNode(value) && own(rules, name)?.insteadOf) || []);
  return replaced.length ? Object.fromEntries(Object.entries(given).filter(([name]) => !replaced.includes(name))) : given;
}

const ruleOf = ({ exact, any }, name) => (exact && Object.hasOwn(exact, name) ? exact[name] : own(any, name));

/** The style facts of the views that a widget draws as itself, such as the field in a search bar. */
export function factsInside({ platform, type, arguments: given = {}, kind }) {
  const rules = contentRules(platform, type, kind);
  return Object.entries(given).flatMap(([name, value]) => (ruleOf(rules, name)?.spread && isNode(value) && value.facts) || []);
}

// The arguments of a widget, with those of the objects that hold some of them.
function readArguments({ platform, type, arguments: given = {}, kind }) {
  const { exact, any } = contentRules(platform, type, kind);
  const output = {};
  const joined = {};
  const inner = [];
  // What the class itself says, such as the text of a page that is loading.
  for (const [name, value] of Object.entries({ ...exact?.$given, ...counted(exact, given) })) {
    // The class decides first, also that an argument changes nothing (`null`).
    const rule = ruleOf({ exact, any }, name);
    // An argument that another one stands for, such as the title of a field with a prompt.
    if (isNaming(rule) && !holds(rule, given)) continue;
    // An object that holds arguments of the widget itself, such as an input decoration. The
    // class of the object may have names of its own for them.
    if (rule?.spread && isNode(value) && (!rule.of || rule.of.includes(value.type))) {
      const held = renamed(readArguments({ platform, type: value.type, arguments: value.arguments }), rule.spread);
      Object.assign(output, readArguments({ platform, type, kind, arguments: held }), output);
      continue;
    }
    // An object that holds arguments of the widget in another argument.
    if (rule?.belongs && isNode(value)) {
      inner.push([rule.belongs, value.arguments]);
      continue;
    }
    // A text and an icon that are one label.
    if (rule?.joins) joined[rule.joins] = { type: rule.type, arguments: { ...joined[rule.joins]?.arguments, [name]: value } };
    else if (!rule?.as && !rule?.wrap) output[name] = value;
    if (!rule?.as && !rule?.wrap) {
      continue;
    }
    const wrapped = rule.wrap && isText(value) ? { type: rule.wrap[0], arguments: { [rule.wrap[1]]: value } } : value;
    const target = rule.as ?? name;
    output[target] = Object.hasOwn(output, target) ? [output[target], wrapped].flat() : wrapped;
  }
  for (const [name, held] of inner)
    if (isNode(output[name])) output[name] = { ...output[name], arguments: { ...held, ...output[name].arguments } };
  for (const [name, label] of Object.entries(joined))
    output[name] = { ...label, arguments: { ...(output[name] === undefined ? {} : { [name]: output[name] }), ...label.arguments } };
  return output;
}

/** The arguments under the names the control table reads: the unlabelled title of a SwiftUI
 * control is its label, and the name of an icon becomes the widget that draws it. */
export const namedArguments = (node) => shownStates(contentRules(node.platform, node.type, node.kind).exact?.$shows, readArguments(node));
