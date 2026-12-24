// The rows of a table and its header, for the rules `rows` and `table` of
// rules/input/content.v1.json. In one form each row holds its cells. In the other, which
// SwiftUI has, a table names its data once and its columns apart from it.
import { isDeepStrictEqual } from "node:util";
import { contentRules } from "./content-rules.mjs";
import { ungrouped } from "./entry-groups.mjs";
import { pathOf, valueAt } from "./key-paths.mjs";
import { holds } from "./rule-conditions.mjs";
import { styleOf } from "./swiped-pages.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isText = (value) => typeof value === "string";
const isNode = (value) => !!value && typeof value === "object" && isText(value.type);
const isContent = (value) => isText(value) || isNode(value);
const lastName = (value) => (isText(value) ? value.split(".").at(-1) : value);
const put = (found, slot, items) => (found.slots[slot] ??= []).push(...items);

const inside = (item, names) => names.map((name) => own(item?.arguments, name)).find((part) => part !== undefined);

/** What a cell shows: a text, or the content its class holds, faded when it only stands in. */
function contentOf(cell, { rows: names, faded: [argument, opacity] = [] }) {
  const content = isText(cell) ? cell : inside(cell, names);
  if (!isContent(content)) return;
  if (own(cell.arguments, argument) !== true) return content;
  return { type: cell.type, declares: [["opacity", opacity]], children: [content] };
}

/** The column a table is sorted by, as a number of its header: `ascending` or `descending`. The
 * table names the column (`sorted`), or the column says so itself (`sortedBy`). */
function sortOf({ sorted: [column, ascending] = [], sortedBy }, given, columns) {
  if (sortedBy) return sortOfColumns(columns, sortedBy, own(given, sortedBy.upsideDown) === true);
  const at = own(given, column) ?? null;
  if (at === null) return {};
  const name = (own(given, ascending) ?? true) ? "ascending" : "descending";
  return Number.isInteger(at) ? { [name]: at } : undefined;
}

function sortOfColumns(columns, { column, order, descending }, isUpsideDown) {
  const at = columns.findIndex((one) => own(one?.arguments, column) === true);
  if (at < 0) return {};
  // A desktop can turn all arrows around.
  const pointsUp = descending.includes(own(columns[at].arguments, order)) !== isUpsideDown;
  return { [pointsUp ? "descending" : "ascending"]: at };
}

/** A row of a table, or a list of them. `cells` names the argument that holds the cells. */
export function rows(found, value, { platform, rule, given }) {
  if (!Array.isArray(value)) return false;
  const lines = rule.cells ? value.map((row) => [inside(row, [rule.cells]) ?? [], row.arguments?.selected]) : [[value]];
  const numbers = sortOf(rule, given, value);
  if (!numbers) return false;
  for (const [cells, selected] of lines) {
    const content = cells.map((cell) => contentOf(cell, rule));
    if (content.includes(undefined)) return false;
    const control = {
      kind: "table-row",
      ...(rule.variant && { variant: rule.variant }),
      ...(selected && { state: ["selected"] }),
      ...(Object.keys(numbers).length && { numbers }),
    };
    put(found, "content", [{ control, content, platform }]);
  }
}

// AppKit has the columns of a table as objects with a width. The cells of every row have the
// width of their column, and a table without a header view shows no header.

const wide = (cell, width) => (isNode(cell) ? { ...cell, declares: [...(cell.declares ?? []), ["width", width]] } : { type: "cell", declares: [["width", width]], children: [cell] });

/** The header of a table and its rows, from its columns and the rows that the rule names. */
export function columns(found, value, { platform, rule: { columns: rule }, given }) {
  if (!Array.isArray(value) || !value.every(isNode)) return false;
  const shown = value.flatMap((column, index) => (own(column.arguments, rule.hidden) === true ? [] : [{ column, index, width: own(column.arguments, "width") ?? contentRules(platform, column.type).exact.$given.width }]));
  const marked = own(given, rule.marked);
  const headers = shown.map(({ column }) => (marked !== undefined && isDeepStrictEqual(column, marked) ? { ...column, arguments: { ...column.arguments, isSelected: true } } : column));
  const size = own(given, rule.size);
  const chosen = (rule.chosen ?? []).flatMap((name) => own(given, name) ?? []);
  // A table can have chosen rows that it does not show as such.
  const isPlain = rule.plain && holds(rule.plain, given);
  const isChosen = (row, index) => !isPlain && (own(row.arguments, "isSelected") ?? chosen.includes(index));
  const rows = [own(given, rule.rows) ?? []].flat().map((row, index) => (chosen.includes(index) || isPlain ? { ...row, arguments: { ...row.arguments, isSelected: isChosen(row, index) } } : row));
  if (!rows.every(isNode)) return false;
  if (own(given, rule.header) !== null) put(found, "header", headers);
  for (const row of rows) {
    const cells = [own(row.arguments, rule.cells) ?? []].flat();
    if (!cells.every(isContent)) return false;
    // The one cell of a group row has all of its width.
    const isGroup = own(row.arguments, rule.group) === true;
    const placed = isGroup ? cells : shown.filter(({ index }) => index < cells.length).map(({ index, width }) => wide(cells[index], width));
    put(found, "content", [{ ...row, arguments: { ...row.arguments, [rule.cells]: placed, ...(size === undefined ? {} : { [rule.size]: size }) } }]);
  }
}

// A column has a title and a key path into the entry of each row. The converter reads the
// value at that path; what a closure makes for a row the producer gives in `content`, one for
// each row on screen.

// The rows on screen: the entry of each, how deep it stands, and whether it holds others.
function entriesOf(given, rule) {
  const written = own(given, rule.rows);
  if (written === undefined) {
    const children = pathOf(own(given, rule.children));
    return [own(given, rule.data) ?? []].flat().map((entry) => ({ entry, depth: 0, holds: children !== undefined && valueAt(entry, children) != null }));
  }
  const visit = (row, depth) => {
    const { [rule.data]: entry, content, isExpanded } = row.arguments ?? {};
    const inner = ungrouped(content, rule.groups);
    const open = isExpanded === true;
    return [{ entry, depth, holds: content !== undefined, open }, ...(open ? inner.flatMap((one) => visit(one, depth + 1)) : [])];
  };
  return ungrouped(written, rule.groups).flatMap((row) => visit(row, 0));
}

function rowControl({ entry, depth, holds, open }, chosen) {
  const state = [...(chosen.includes(own(entry, "id")) ? ["selected"] : []), ...(open ? ["expanded"] : [])];
  const numbers = { ...(holds ? { children: 1 } : {}), ...(depth ? { depth } : {}) };
  return { kind: "table-row", ...(state.length ? { state } : {}), ...(Object.keys(numbers).length ? { numbers } : {}) };
}

/** The column that the order names first, with the direction of its arrow. */
function firstOrder(columns, order) {
  const first = [order ?? []].flat()[0]?.arguments;
  const wanted = pathOf(first?._);
  const place = columns.findIndex((column) => wanted !== undefined && pathOf(column.arguments?.value) === wanted);
  return place < 0 ? {} : { numbers: { [/(^|\.)reverse$/.test(first.order) ? "descending" : "ascending"]: place } };
}

// What an application says of a column that every row of the table knows too: `kept` names one with
// a width of its own, `at-end` and `at-middle` one with its texts at that side.
const SIDES = { trailing: ["at-end", "end"], numeric: ["at-end", "end"], center: ["at-middle", "center"] };
const sideOf = (column) => own(SIDES, lastName(column.arguments?.alignment));

function columnNumbers(columns) {
  const places = (name, holds) => columns.flatMap((column, at) => (holds(column) ? [at] : [])).map((at, count) => [count ? `${name}-${count + 1}` : name, at]);
  const has = (name) => (column) => sideOf(column)?.[0] === name;
  return Object.fromEntries([...places("kept", (column) => Number.isFinite(column.arguments?.width)), ...places("at-end", has("at-end")), ...places("at-middle", has("at-middle"))]);
}

/** A cell or a title in the width that its column was given. */
function inColumn(item, column) {
  const width = column.arguments?.width;
  if (!Number.isFinite(width)) return item;
  const side = sideOf(column);
  const declares = [["width", width], ...(side ? [["display", "flex"], ["justifyContent", side[1]]] : [])];
  return isNode(item) || item.control ? { ...item, declares: [...(item.declares ?? []), ...declares] } : { type: "cell", declares, children: [item] };
}

/** The style of the table as a number for its edge, and whether every second row has a band. */
function tableStyle(found, given, { by, edges, bands }) {
  const { name, given: said } = styleOf(own(given, by));
  if (edges.includes(name)) {
    found.numbers.bordered = 1;
    found.variant = "full-width";
  }
  if (own(said, bands) !== false) found.numbers.striped = 1;
}

const withNumbers = (control, numbers) => (Object.keys(numbers).length ? { ...control, numbers } : control);

/** The header as a control of its own for each column, for a platform that draws it so. */
function headed(found, columns, titles, { ascending, descending }, numbers, platform) {
  const sorted = ascending ?? descending;
  const headers = titles.map((title, at) => {
    const control = { kind: "table-column", ...(at === sorted ? { state: ["selected"], numbers: { ascending: ascending === undefined ? 0 : 1 } } : {}) };
    return inColumn({ control, slots: { label: [title] }, content: [], platform }, columns[at]);
  });
  put(found, "header", headers);
  Object.assign(found.numbers, { fills: 1 }, numbers);
}

/** The header and the rows of a table, from its columns and what the rule names for its data. */
export function table(found, value, { platform, rule: { table: rule }, given }) {
  const all = ungrouped(value, rule.groups);
  if (!all.every(isNode)) return false;
  const columns = all.filter((column) => lastName(column.arguments?.defaultVisibility) !== "hidden");
  const titles = columns.map((column) => column.arguments?._);
  const rows = entriesOf(given, rule);
  const cellOf = ({ entry }, index) => ({ arguments: { content, value } = {} }) => (content === undefined ? valueAt(entry, pathOf(value)) : [content].flat()[index]);
  const cells = rows.map((row, index) => columns.map(cellOf(row, index)));
  if (![...titles, ...cells.flat()].every(isContent) || columns.some(({ unread }) => unread)) return false;
  const chosen = [own(given, rule.selection) ?? []].flat();
  const order = firstOrder(columns, own(given, rule.order));
  const numbers = columnNumbers(columns);
  const placed = (item, place) => inColumn(item, columns[place]);
  if (rule.style) {
    tableStyle(found, given, rule.style);
    headed(found, columns, titles, order.numbers ?? {}, numbers, platform);
    if (rows.some(({ holds }) => holds)) found.numbers.outline = 1;
  } else put(found, "content", [{ control: withNumbers({ kind: "table-row", variant: "header" }, { ...order.numbers, ...numbers }), content: titles.map(placed), platform }]);
  const lines = rows.map((row, index) => {
    const control = rowControl(row, chosen);
    return { control: withNumbers(control, { ...control.numbers, ...numbers }), content: cells[index].map(placed), platform };
  });
  put(found, "content", lines);
}
