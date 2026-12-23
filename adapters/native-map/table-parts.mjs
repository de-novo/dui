// What a container says about the widgets inside it. A row of a UITableView does not know
// whether the table is edited, which style it has or whether another row follows, so the
// control of the row gets that here: rules/input/content.v1.json names the arguments that go
// inside (`$passes`) and the styles of a table with sections (`$sections`).
import { contentRules } from "./content-rules.mjs";
import { holds } from "./rule-conditions.mjs";

const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const isEntry = (value) => isNode(value) || Boolean(value?.control);
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);

// A change to every widget in a value, a list of them or one alone.
const eachNode = (value, change) => (Array.isArray(value) ? value.map((one) => (isEntry(one) ? change(one) : one)) : isEntry(value) ? change(value) : value);

/** The rules hold for the arguments a widget has: `arguments` go to the classes in `to`, under
 * what those say themselves. */
function passed(node, passes, kindOf) {
  const going = passes.filter((rule) => holds(rule, node.arguments ?? {}));
  if (!going.length) return node;
  const change = (inner) =>
    going
      .filter(({ to }) => to.some((name) => name === kindOf(inner) || inner.type?.startsWith(name)))
      .reduce((one, rule) => ({ ...one, arguments: { ...rule.arguments, ...one.arguments } }), inner);
  const output = { ...node };
  for (const key of ["children", "content"]) if (node[key]) output[key] = eachNode(node[key], change);
  if (node.arguments) output.arguments = Object.fromEntries(Object.entries(node.arguments).map(([name, value]) => [name, eachNode(value, change)]));
  return output;
}

/** The numbers of the entries of a table in a style, from the kinds of all of them. In a plain
 * table a line follows every row; in another style each section is a ground with two ends. */
export function sectionNumbers(kinds, style, hasLines = true) {
  const isRow = (at) => kinds[at] === "list-row";
  return kinds.map((kind, at) => {
    const [begins, ends] = [!isRow(at - 1), !isRow(at + 1)];
    if (kind === "list-section-header") return at > 0 ? { below: 1 } : {};
    if (kind !== "list-row") return {};
    const line = hasLines && (style === "plain" || !ends) ? { line: 1 } : {};
    if (style === "plain") return line;
    return { ...line, ...(hasLines ? {} : { bare: 1 }), ...(begins ? { first: 1 } : {}), ...(ends ? { last: 1 } : {}), ...(at === 0 ? { untitled: 1 } : {}) };
  });
}

/** The rows and the titles of a table with what its style and their place give them. */
function sectioned(node, { styles, usual, among }, kindOf) {
  const given = node.arguments ?? {};
  const style = styles[lastName(given.style)] ?? usual;
  const name = among.find((one) => Array.isArray(given[one]));
  const entries = name ? given[name] : (node.children ?? node.content);
  if (!Array.isArray(entries)) return { ...node, gives: { variant: style } };
  const numbers = sectionNumbers(entries.map((one) => (isEntry(one) ? kindOf(one) : undefined)), style, lastName(given.separatorStyle) !== "none");
  const told = entries.map((one, at) => (["list-row", "list-section-header"].includes(kindOf(one)) ? { ...one, gives: { variant: style, numbers: numbers[at] } } : one));
  const output = { ...node, gives: { variant: style } };
  if (name) output.arguments = { ...given, [name]: told };
  else output[node.children ? "children" : "content"] = told;
  return output;
}

/** A widget whose inner ones know what it says about them. */
export function withParts(node, kindOf) {
  const { $passes: passes, $sections: sections } = contentRules(node.platform, node.type).exact ?? {};
  const told = passes ? passed(node, passes, kindOf) : node;
  return sections ? sectioned(told, sections, kindOf) : told;
}
