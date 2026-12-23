// The rows of a table that names its data once and its columns apart from it, as SwiftUI does:
// a column has a title and a key path into the entry of each row. The converter reads the
// value at that path; what a closure makes for a row the producer gives in `content`, one for
// each row on screen.
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const isContent = (value) => typeof value === "string" || isNode(value);
const put = (found, slot, items) => (found.slots[slot] ??= []).push(...items);

// `\Entry.name.first` and `name.first` are one path.
const pathOf = (value) => (typeof value === "string" ? value.replace(/^\\\w*\./, "") : undefined);
const at = (entry, path) => path?.split(".").reduce((inner, name) => own(inner, name), entry);

// The rows on screen: the entry of each, how deep it stands, and whether it holds others.
function rowsOf(given, rule) {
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
function sorted(columns, order) {
  const first = [order ?? []].flat()[0]?.arguments;
  const wanted = pathOf(first?._);
  const place = columns.findIndex((column) => wanted !== undefined && pathOf(column.arguments?.value) === wanted);
  return place < 0 ? {} : { numbers: { [/(^|\.)reverse$/.test(first.order) ? "descending" : "ascending"]: place } };
}

/** The header and the rows of a table, from its columns and what the rule names for its data. */
export function table(found, columns, { platform, rule: { table: rule }, given }) {
  if (!Array.isArray(columns) || !columns.every(isNode)) return false;
  const titles = columns.map((column) => column.arguments?._);
  const rows = rowsOf(given, rule);
  const cellOf = ({ entry }, index) => ({ arguments: { content, value } = {} }) => (content === undefined ? at(entry, pathOf(value)) : [content].flat()[index]);
  const cells = rows.map((row, index) => columns.map(cellOf(row, index)));
  if (![...titles, ...cells.flat()].every(isContent) || columns.some(({ unread }) => unread)) return false;
  const chosen = [own(given, rule.selection) ?? []].flat();
  const header = { kind: "table-row", variant: "header", ...sorted(columns, own(given, rule.order)) };
  put(found, "content", [{ control: header, content: titles, platform }, ...rows.map((row, index) => ({ control: rowControl(row, chosen), content: cells[index], platform }))]);
}
