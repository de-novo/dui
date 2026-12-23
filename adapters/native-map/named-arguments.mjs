// The arguments of a widget under the names that the tables read. SwiftUI titles have no
// label, an icon is given by its name, and some arguments are an object that holds others.
import { contentRules } from "./content-rules.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isText = (value) => typeof value === "string";
const isNode = (value) => !!value && typeof value === "object" && isText(value.type);

// A rule that only gives an argument another name or form (`namedArguments`).
export const isNaming = (rule) => Boolean(rule?.as || rule?.wrap || rule?.spread || rule?.joins);

// The arguments of an object that means something else by a name than the widget does.
const renamed = (given, names) => Object.fromEntries(Object.entries(given).map(([name, value]) => [own(names, name) ?? name, value]));

/** The arguments under the names the control table reads: the unlabelled title of a SwiftUI
 * control is its label, and the name of an icon becomes the widget that draws it. */
export function namedArguments({ platform, type, arguments: given = {}, kind }) {
  const { exact, any } = contentRules(platform, type, kind);
  const output = {};
  const joined = {};
  for (const [name, value] of Object.entries(given)) {
    const rule = own(exact, name) ?? own(any, name);
    // An object that holds arguments of the widget itself, such as an input decoration. The
    // class of the object may have names of its own for them.
    if (rule?.spread && isNode(value)) {
      const inner = renamed(namedArguments({ platform, type: value.type, arguments: value.arguments }), rule.spread);
      Object.assign(output, namedArguments({ platform, type, kind, arguments: inner }), output);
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
  for (const [name, label] of Object.entries(joined))
    output[name] = { ...label, arguments: { ...(output[name] === undefined ? {} : { [name]: output[name] }), ...label.arguments } };
  return output;
}
