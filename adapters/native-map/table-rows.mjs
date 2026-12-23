// The rows of a table and its header, for the rules `rows` and `table` of
// rules/input/content.v1.json. In one form each row holds its cells. In the other, which
// SwiftUI has, a table names its data once and its columns apart from it.
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isText = (value) => typeof value === "string";
const isNode = (value) => !!value && typeof value === "object" && isText(value.type);
const isContent = (value) => isText(value) || isNode(value);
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
  if (sortedBy) return sortOfColumns(columns, sortedBy);
  const at = own(given, column) ?? null;
  if (at === null) return {};
  const name = (own(given, ascending) ?? true) ? "ascending" : "descending";
  return Number.isInteger(at) ? { [name]: at } : undefined;
}

function sortOfColumns(columns, { column, order, descending }) {
  const at = columns.findIndex((one) => own(one?.arguments, column) === true);
  if (at < 0) return {};
  return { [descending.includes(own(columns[at].arguments, order)) ? "descending" : "ascending"]: at };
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

// A column has a title and a key path into the entry of each row. The converter reads the
// value at that path; what a closure makes for a row the producer gives in `content`, one for
// each row on screen.

// `\Entry.name.first` and `name.first` are one path.
const pathOf = (value) => (isText(value) ? value.replace(/^\\\w*\./, "") : undefined);
const at = (entry, path) => path?.split(".").reduce((inner, name) => own(inner, name), entry);

// The rows on screen: the entry of each, how deep it stands, and whether it holds others.
function entriesOf(given, rule) {
  const written = own(given, rule.rows);
  if (written === undefined) {
    const children = pathOf(own(given, rule.children));
    return [own(given, rule.data) ?? []].flat().map((entry) => ({ entry, depth: 0, holds: children !== undefined && at(entry, children) != null }));
  }
  const visit = (row, depth) => {
    const { [rule.data]: entry, content, isExpanded } = row.arguments ?? {};
    const inner = [content ?? []].flat();
    const open = isExpanded === true;
    return [{ entry, depth, holds: content !== undefined, open }, ...(open ? inner.flatMap((one) => visit(one, depth + 1)) : [])];
  };
  return [written].flat().flatMap((row) => visit(row, 0));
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

/** The header and the rows of a table, from its columns and what the rule names for its data. */
export function table(found, columns, { platform, rule: { table: rule }, given }) {
  if (!Array.isArray(columns) || !columns.every(isNode)) return false;
  const titles = columns.map((column) => column.arguments?._);
  const rows = entriesOf(given, rule);
  const cellOf = ({ entry }, index) => ({ arguments: { content, value } = {} }) => (content === undefined ? at(entry, pathOf(value)) : [content].flat()[index]);
  const cells = rows.map((row, index) => columns.map(cellOf(row, index)));
  if (![...titles, ...cells.flat()].every(isContent) || columns.some(({ unread }) => unread)) return false;
  const chosen = [own(given, rule.selection) ?? []].flat();
  const header = { kind: "table-row", variant: "header", ...firstOrder(columns, own(given, rule.order)) };
  put(found, "content", [{ control: header, content: titles, platform }, ...rows.map((row, index) => ({ control: rowControl(row, chosen), content: cells[index], platform }))]);
}
