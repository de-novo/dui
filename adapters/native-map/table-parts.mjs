// What a container says about the widgets inside it. A row of a UITableView does not know
// whether the table is edited, which style it has or whether another row follows, so the
// control of the row gets that here: rules/input/content.v1.json names the arguments that go
// inside (`$passes`) and the styles of a table with sections (`$sections`). A list whose children
// are any views makes the rows itself (`$rows`).
import { asTable } from "./collection-lists.mjs";
import { partOf } from "./content-actions.mjs";
import { contentRules } from "./content-rules.mjs";
import { editedRow, editingNames, editsIn, editsOf } from "./edited-rows.mjs";
import { branched, outlineOf, placedRow } from "./outline-rows.mjs";
import { framed } from "./framed-pictures.mjs";
import { DRESS, dressIn, dressOf, withLineColors } from "./row-dress.mjs";
import { rowLabel, tintColor } from "./row-labels.mjs";
import { inColumns } from "./form-rows.mjs";
import { withCellLines } from "./list-separators.mjs";
import { holds } from "./rule-conditions.mjs";
import { spaced } from "./section-spacing.mjs";
import { scrolled } from "./scroll-position.mjs";

const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const isEntry = (value) => isNode(value) || Boolean(value?.control);
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);

/// Whether a type is this class, or an instance that this factory makes (`checkmark(displayed:)`).
const isOf = (type, name) => type === name || Boolean(type?.startsWith(`${name}(`));

// A change to every widget in a value, a list of them or one alone.
const eachNode = (value, change) => (Array.isArray(value) ? value.map((one) => (isEntry(one) ? change(one) : one)) : isEntry(value) ? change(value) : value);

/** The rules hold for the arguments a widget has: `arguments` go to the classes in `to`, under
 * what those say themselves, also inside the classes in `through`. */
function passed(node, passes, kindOf) {
  const going = passes.filter((rule) => holds(rule, node.arguments ?? {}));
  if (!going.length) return node;
  const reached = (inner, rules) =>
    rules
      .filter(({ to }) => to.some((name) => name === kindOf(inner) || isOf(inner.type, name)))
      .reduce((one, rule) => ({ ...one, arguments: { ...rule.arguments, ...one.arguments } }), inner);
  // A group or a section only holds them (`through`): what the container says goes on inside.
  const change = (inner) => {
    const further = going.filter(({ through }) => through?.includes(inner.type)).map((rule) => ({ ...rule, when: undefined }));
    return passed(reached(inner, going), further, kindOf);
  };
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

/** What a table says of the room of its titles and of the ends of its sections: `heights` names the
 * numbers of a title for these arguments. A height that UIKit works out itself is no number. */
const heightsOf = (given, heights = {}) => Object.fromEntries(Object.entries(heights).flatMap(([name, number]) => (Number.isFinite(given[name]) && given[name] >= 0 ? [[number, given[name]]] : [])));

/** The rows and the titles of a table with what its style and their place give them, and what the
 * layout of a collection view says of their lines (`cells`). */
function sectioned({ cells, ...node }, { styles, usual, among, heights }, kindOf) {
  const given = node.arguments ?? {};
  const style = styles[lastName(given.style)] ?? usual;
  const name = among.find((one) => Array.isArray(given[one]));
  const entries = name ? given[name] : (node.children ?? node.content);
  if (!Array.isArray(entries)) return { ...node, gives: { variant: style } };
  const numbers = sectionNumbers(entries.map((one) => (isEntry(one) ? kindOf(one) : undefined)), style, lastName(given.separatorStyle) !== "none");
  const said = heightsOf(given, heights);
  const numbersOf = (at, kind) => (kind === "list-section-header" ? { ...numbers[at], ...said } : cells ? withCellLines(numbers[at], cells) : numbers[at]);
  const told = entries.map((one, at) => (["list-row", "list-section-header"].includes(kindOf(one)) ? { ...one, gives: { variant: style, numbers: numbersOf(at, kindOf(one)) } } : one));
  const output = { ...node, gives: { variant: style } };
  if (name) output.arguments = { ...given, [name]: told };
  else output[node.children ? "children" : "content"] = told;
  return output;
}

/** The argument or the field that holds the children of a widget. */
const childrenOf = ({ arguments: given = {}, children, content }) =>
  Array.isArray(given.content) || isEntry(given.content) ? ["arguments", [given.content].flat()] : children ? ["children", children] : ["content", content ?? []];

function withChildren(node, change) {
  const [field, items] = childrenOf(node);
  const changed = change(items);
  return field === "arguments" ? { ...node, arguments: { ...node.arguments, content: changed } } : { ...node, [field]: changed };
}

// A group says nothing of its own when its other arguments show nothing, such as the data of a loop.
function isBare({ type, arguments: given = {}, facts, declares }, platform) {
  const { exact = {} } = contentRules(platform, type);
  return !facts && !declares && Object.keys(given).every((name) => name === "content" || exact[name] === null || exact[name]?.through);
}

/** The list with the rows that its closure made as its content. */
function filledBy({ arguments: given = {}, ...list }, made) {
  const { [made]: rows, ...others } = given;
  return { ...list, arguments: rows === undefined ? given : { ...others, content: rows } };
}

/** What some arguments of a widget show, and the widget without them. */
function takenOut(node, names) {
  const given = node.arguments ?? {};
  const shown = names.flatMap((name) => [given[name] ?? []].flat());
  return [shown, { ...node, arguments: Object.fromEntries(Object.entries(given).filter(([name]) => !names.includes(name))) }];
}

/** The list or the group with the rows of its data that hold others as groups of their own. */
function withBranches(node, rule) {
  const rows = branched(childrenOf(node)[1], node.arguments, rule);
  return rows ? withChildren(takenOut(node, [rule.tree.holds])[1], () => rows) : node;
}

/** The rows of a list that stand in no section as sections of their own, for a platform that
 * draws them so (`loose`). */
function inSections(items, type, control) {
  const output = [];
  let open;
  for (const one of items) {
    if (one.control?.kind === "list-section") {
      output.push(one);
      open = undefined;
    } else if (open) open.push(one);
    else output.push({ type, control, slots: {}, content: (open = [one]) });
  }
  return output;
}

const PROMINENCE = "badgeProminence";
const TINT = "listItemTint";
const HEADER = "headerProminence";

/** The badge a row shows at its end, which SwiftUI keeps on the view of the row. A list or a
 * section can say for all its rows how strong a badge is; zero is no badge. `pale` names the number
 * of a weaker badge, where the platform draws one. */
function badgeOf(one, usual, marks) {
  const [[badge], bare] = takenOut(one, ["badge"]);
  const [[prominence = usual], rest] = takenOut(bare, [PROMINENCE]);
  if (badge === undefined || badge === null || badge === 0) return { rest };
  const strength = { increased: "prominentBadge", ...(marks.pale ? { decreased: marks.pale } : {}) }[lastName(prominence)];
  return { rest, badge: typeof badge === "number" ? String(badge) : badge, numbers: strength ? { [strength]: 1 } : {} };
}

/** The values that a node gives under some names, by name, and the node without them. */
function saidBy(node, names) {
  const [, rest] = takenOut(node, names);
  return [Object.fromEntries(names.filter((name) => node.arguments?.[name] !== undefined).map((name) => [name, node.arguments[name]])), rest];
}

/** A row without the tint that it or its section says, and what that makes of the symbol of its
 * label. A tint that says nothing known stays on the row, which reports it. */
function tinted(row, usual) {
  const [[tint = usual], rest] = takenOut(row, [TINT]);
  if (tint === undefined) return { one: rest };
  if (lastName(tint) === "monochrome") return { one: rest, numbers: { monochrome: 1 } };
  const color = tintColor(tint);
  return color ? { one: rest, color } : { one: { ...rest, arguments: { ...rest.arguments, [TINT]: tint } } };
}

/** A row with the view behind it and its lines, as the app says them. */
function dressed(row, said) {
  if (!row.control || !Object.keys(said ?? {}).length) return row;
  const { slots, numbers, unread, tints } = dressOf(said);
  const all = { ...row.control.numbers, ...numbers };
  const control = { ...row.control, ...(Object.keys(all).length ? { numbers: all } : {}) };
  return { ...row, control, slots: { ...row.slots, ...slots }, ...(Object.keys(tints).length ? { tints } : {}), ...(Object.keys(unread).length ? { unread: [...(row.unread ?? []), ...Object.keys(unread)] } : {}) };
}

/** A list with a row around each child that is none. Only inside a list a section is a control: its
 * children are rows under its title. A group that says nothing else stands for its children. */
function rowed(list, rule, kindOf) {
  const given = list.arguments ?? {};
  const chosen = [given[rule.chosen] ?? []].flat();
  const variant = rule.styles?.[lastName(given.listStyle)] ?? rule.usual;
  const control = { kind: "list-section", ...(variant ? { variant } : {}) };
  const edit = editingNames(rule);
  const sectionOf = (one, around) => {
    const [title, untitled] = takenOut(one, ["_", "header"]);
    const [footer, rest] = takenOut(untitled, ["footer"]);
    const slots = Object.fromEntries(Object.entries({ title, footer }).filter(([, items]) => items.length));
    const stands = title.length && lastName(one.arguments?.[HEADER] ?? around.header) === "increased";
    return { ...withRows(rest, around), control: stands ? { ...control, numbers: { prominent: 1 } } : control, slots };
  };
  // What a list or a section says for all its rows, unless a row says it itself.
  const said = [...(rule.badges ? [PROMINENCE] : []), ...(rule.labels ? [TINT] : []), ...(rule.headers ? [HEADER] : []), ...(rule.dressed ? DRESS : [])];
  const saidIn = (node, around) => {
    const [values, rest] = saidBy(node, said);
    const { [PROMINENCE]: usual = around.usual, [TINT]: tint = around.tint, [HEADER]: header = around.header, ...dress } = values;
    return [{ ...around, usual, tint, header, dress: dressIn(around.dress, dress) }, rest];
  };
  const rowOf = (given, around) => {
    if (!isNode(given)) return dressed(plainRow(given, around), around.dress);
    const [own, one] = rule.dressed ? saidBy(given, DRESS) : [{}, given];
    const [, shown] = takenOut(one, edit.row);
    return dressed(edited(shown, one, around), dressIn(around.dress, own));
  };
  const edited = (shown, one, around) => editedRow(plainRow(shown, around), around.edits, one.arguments, rule, chosen.includes(one.arguments?.tag));
  const plainRow = (written, { usual, tint: outerTint }) => {
    const { one, color, numbers: tint } = rule.labels && isNode(written) ? tinted(written, outerTint) : { one: written };
    const states = chosen.includes(one.arguments?.tag) ? ["selected"] : [];
    const { rest, badge, numbers } = rule.badges && isNode(one) ? badgeOf(one, usual, rule.badges) : { rest: one };
    const isRow = isEntry(one) && kindOf(one) === "list-row";
    const gives = { ...one.gives, states, ...(numbers ? { numbers } : {}) };
    if (isRow) return { ...rest, ...(badge ? { arguments: { ...rest.arguments, badge } } : {}), gives };
    const link = rule.links?.[one.type];
    const { label, hasIcon } = rule.labels && isEntry(one) && kindOf(one) === "icon-label" ? rowLabel(rest, rule.labels, color) : { label: rest };
    const row = { ...partOf(label, "list-row", states), ...(link ? { content: takenOut(rest, link)[0] } : {}) };
    const facts = { ...numbers, ...(hasIcon ? { ...rule.labels.numbers, ...tint } : {}) };
    return { ...row, control: { ...row.control, ...(Object.keys(facts).length ? { numbers: facts } : {}) }, ...(badge ? { slots: { badge: [badge] } } : {}) };
  };
  const rowsOf = (around, depth = 0) => (given) => {
    const isGroup = rule.groups.includes(given.type);
    const one = isGroup ? takenOut(withBranches(given, rule), edit.group)[1] : given;
    const inside = isGroup ? { ...around, edits: editsIn(around.edits, given.arguments, rule) } : around;
    if (isGroup && isBare(one, list.platform)) return childrenOf(one)[1].flatMap(rowsOf(inside, depth));
    const holder = outlineOf(one, rule);
    if (holder) return [placedRow(rowOf(holder.label, around), { depth, open: holder.open }), ...holder.inner.flatMap(rowsOf(around, depth + 1))];
    if (rule.sections.includes(one.type)) return [sectionOf(one, around)];
    return [placedRow(rowOf(one, around), { depth })];
  };
  function withRows(node, around) {
    const [inside, rest] = saidIn(node, around);
    return withChildren(rest, (items) => withLineColors(items.flatMap(rowsOf(inside))));
  }
  const edits = editsOf(given, rule);
  if (!rule.loose) return withRows(list, { edits });
  // A tint colors the rows of a section and a row, never those of the list that says it.
  const [around, rest] = saidIn(list, { edits });
  const [[spacing], bare] = takenOut(rest, ["listSectionSpacing"]);
  const filled = withChildren(bare, (items) => spaced(inSections(withLineColors(items.flatMap(rowsOf({ ...around, tint: undefined }))), rule.sections[0], control), spacing));
  return { ...filled, gives: { variant, numbers: { sections: 1 } } };
}

/** What an inner widget says by one argument: its name, or `{ name, type, unless }`, which
 * takes only an object of that type whose own arguments are not those of `unless`. */
function tellsOf(one, argument) {
  if (typeof argument === "string") return one.arguments?.[argument];
  const value = one.arguments?.[argument.name];
  return value?.type === argument.type && !holds({ when: argument.unless }, value.arguments ?? {}) ? value : undefined;
}

/** What the widgets of the classes in `from` say of themselves that the container draws, such as
 * the letter of each section in the index beside a list. */
function gathered(node, { from, argument, into }) {
  const inside = [node.children, node.content, ...Object.values(node.arguments ?? {})].flat().filter((one) => from.includes(one?.type));
  const values = inside.flatMap((one) => [argument].flat().map((name) => tellsOf(one, name))).filter((value) => value != null);
  return values.length ? { ...node, arguments: { ...node.arguments, [into]: values } } : node;
}

/** A widget whose inner ones know what it says about them, and that knows what they say. */
export function withParts(widget, kindOf) {
  const { $frame: frame } = contentRules(widget.platform, widget.type).exact ?? {};
  if (frame) return framed(widget, frame);
  const { $passes: passes, $gathers: gathers, $rows: rows, $scroll: scroll, $list: list, $titles: titles } = contentRules(widget.platform, widget.type).exact ?? {};
  const placed = scroll ? scrolled(widget, scroll) : widget;
  const node = gathers ? gathered(placed, gathers) : placed;
  const told = passes ? passed(node, passes, kindOf) : node;
  const filled = rows && holds(rows, told.arguments ?? {}) ? rowed(withBranches(filledBy(told, rows.made), rows), rows, kindOf) : told;
  const beside = titles ? inColumns(filled, titles, { read: (one) => childrenOf(one)[1], write: (one, cells) => withChildren(one, () => cells) }) : filled;
  const table = asTable(beside, list);
  const sections = contentRules(table.platform, table.type).exact?.$sections;
  return sections ? sectioned(table, sections, kindOf) : table;
}
