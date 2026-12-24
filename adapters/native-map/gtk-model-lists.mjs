// The rows of the lists of GTK that show a model: a list, a grid and a table take a view for each
// row from a factory, and the older views read the columns of a table of values. A factory runs
// code of the app or builds a template, so its `result` has the view of each row on show.
// `modelLists` of rules/input/content names the classes.
import { returned } from "./callback-results.mjs";
import { modelRows } from "./gtk-models.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const known = (object) => Object.fromEntries(Object.entries(object).filter(([, value]) => value !== undefined));
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const without = (given, names) => Object.fromEntries(Object.entries(given).filter(([name]) => !names.includes(name)));
const inStates = (states) => (states.length ? { gives: { states } } : {});

/** The node with these rows after its header, or with the reason why it has none. */
const filled = (node, taken, { rows = [], unknown }) => ({ ...node, arguments: without(node.arguments, taken), children: [...(node.children ?? []), ...rows], ...(unknown && { unknown }) });

/** What the factory made for each row. A list without a factory shows empty rows. */
function viewsOf(factory, count) {
  if (factory === undefined || factory === null) return { views: Array(count ?? 0).fill(undefined) };
  const views = returned(factory);
  if (!Array.isArray(views)) return { unknown: `What the code in factory of ${factory.type ?? "the list"} returns is not known` };
  if (count !== undefined && views.length !== count) return { unknown: `The factory made ${views.length} views for ${count} rows` };
  return { views };
}

/** What a list item or a header holds: a view alone stands for its child. */
const heldBy = (view, holder) => (isNode(view) && view.type === holder ? { ...view.arguments } : { child: view });

/** The rows of a list, a grid or a table: `cells` has what each factory made for each row. */
function shownRows(rules, { model }, factories) {
  const { rows, unknown } = model === undefined || model === null ? {} : modelRows(rules.models, model);
  // A factory says how many rows there are, also when the model does not.
  const made = factories.map((factory) => viewsOf(factory, rows?.length));
  const reason = made.find((one) => one.unknown)?.unknown ?? (made.length && !made.some(({ views }) => views.length) ? unknown : undefined);
  if (reason) return { unknown: reason };
  const count = Math.max(0, ...made.map(({ views }) => views.length));
  return { rows: Array.from({ length: count }, (_, at) => ({ ...rows?.[at], cells: made.map(({ views }) => views[at]) })) };
}

/** The titles that the factory for headers made for the sections, as rows before the first row of each: a function
 * of the place of a row. A list without one has none. */
function titlesOf(headers, rows, variant) {
  if (!headers) return { before: () => [] };
  const titles = returned(headers);
  const starts = rows.flatMap(({ starts }, at) => (starts || at === 0 ? [at] : []));
  if (!Array.isArray(titles) || titles.length !== starts.length) return { before: () => [], unknown: "What the code in header-factory of the list returns is not known" };
  const titled = (view) => ({ type: "GtkListHeader", control: { kind: "list-section-header", ...(variant && { variant }) }, children: [heldBy(view, "GtkListHeader").child].filter((inside) => inside !== undefined) });
  return { before: (at) => (starts.includes(at) ? [titled(titles[starts.indexOf(at)])] : []) };
}

/** What the header of a table shows of its order: each column that can be sorted keeps the room of
 * an arrow, and the one that is sorted has it. */
function orderOf(columns, sorter) {
  const at = columns.flatMap(({ sorter: own }, place) => (own ? [place] : []));
  const sortable = Object.fromEntries(at.map((place, index) => [index ? `sortable-${index + 1}` : "sortable", place]));
  const { "primary-sort-column": primary, "primary-sort-order": order = "ascending" } = sorter?.arguments ?? {};
  if (!primary) return { numbers: sortable };
  const { title, id } = primary.arguments ?? { title: primary };
  const sorted = columns.findIndex((column) => (id === undefined ? column.title === title : column.id === id));
  if (sorted < 0) return { numbers: sortable, unknown: "The column that the table is sorted by is not one of its columns" };
  const isUp = /(^|_)ascending$/i.test(order);
  // The arrow of that column takes its room already.
  const others = Object.fromEntries(at.filter((place) => place !== sorted).map((place, index) => [index ? `sortable-${index + 1}` : "sortable", place]));
  return { numbers: { ...others, [isUp ? "ascending" : "descending"]: sorted } };
}

const does = {
  /** A row, or a cell of a grid, for each view of the factory. Where a section begins, the view
   * of the factory for headers stands before it. */
  items(node, { row, variant }, rules) {
    const { model, factory, "header-factory": headers } = node.arguments;
    const { rows, unknown } = shownRows(rules, { model }, [factory]);
    if (unknown) return filled(node, ["model", "factory", "header-factory"], { unknown });
    // Where the titles of the sections of a grid stand between its cells is not measured.
    if (headers && row === "grid-cell") return filled(node, ["model", "factory", "header-factory"], { unknown: "The titles of the sections of a grid are not converted" });
    const { before, unknown: wrong } = titlesOf(headers, rows);
    // With one number of columns only, each cell has its share of the width.
    const { "min-columns": least = 1, "max-columns": most = 7 } = node.arguments;
    const numbers = row === "grid-cell" && least === most ? { numbers: { share: 1 / most } } : {};
    const items = rows.flatMap(({ cells: [view], selected }, at) => {
      const held = heldBy(view, "GtkListItem");
      return [...before(at), { type: "GtkListItem", control: { kind: row, ...(variant && { variant }), ...numbers }, ...inStates((selected ?? held.selected) ? ["selected"] : []), children: [held.child].filter((child) => child !== undefined) }];
    });
    return filled(node, ["model", "factory", "header-factory"], { rows: items, unknown: wrong });
  },

  /** A row with the titles of the columns, and one with a cell of each column for each row. */
  table(node, { row }, rules) {
    const { model, columns, "header-factory": headers, sorter } = node.arguments;
    if (!Array.isArray(columns)) return node;
    const shown = columns.map(({ arguments: given = {} }) => given).filter(({ visible }) => visible !== false);
    const { rows = [], unknown } = shownRows(rules, { model }, shown.map(({ factory }) => factory ?? null));
    const kept = shown.flatMap(({ expand }, at) => (expand === true ? [] : [at]));
    const widths = kept.length === shown.length ? {} : Object.fromEntries(kept.map((at, place) => [place ? `kept-${place + 1}` : "kept", at]));
    const line = (cells, { variant, states = [], numbers = widths }) => ({ type: variant ? "GtkColumnViewTitle" : "GtkColumnViewRow", control: { kind: row, ...(variant && { variant }), ...(Object.keys(numbers).length && { numbers }) }, ...inStates(states), children: cells.map((cell) => cell ?? "") });
    const order = orderOf(shown, sorter);
    const title = line(shown.map(({ title }) => title ?? ""), { variant: "header", numbers: { ...widths, ...order.numbers } });
    const { before, unknown: untitled } = titlesOf(headers, rows, "table");
    const lines = rows.flatMap(({ cells, selected }, at) => {
      const held = cells.map((cell) => heldBy(cell, "GtkColumnViewCell"));
      return [...before(at), line(held.map(({ child }) => child), { states: (selected ?? held.some((one) => one.selected)) ? ["selected"] : [] })];
    });
    return filled(node, ["model", "columns", "header-factory", "sorter"], { rows: [title, ...lines], unknown: unknown ?? untitled ?? order.unknown });
  },

  /** The rows of a table of values, those of an open row below it. The renderers of a column take
   * their `attributes` from the columns of the table. */
  tree(node, { row }, rules) {
    const { model, columns, "expander-column": expander } = node.arguments;
    if (model === undefined || model === null) return node;
    const { rows, unknown } = modelRows(rules.models, model);
    const shown = (columns ?? []).filter(({ arguments: given = {} }) => given.visible !== false);
    const titles = shown.map((one) => ({ ...one, arguments: without(one.arguments ?? {}, ["cells"]) }));
    const at = Math.max(0, shown.findIndex(({ arguments: given = {} }) => given.title !== undefined && given.title === (expander?.arguments?.title ?? expander)));
    // A list of rows leaves no room before them for the arrow of a tree.
    const isFlat = model.type !== "GtkTreeStore" && !rows?.some(({ value }) => value.children?.length);
    const rowOf = (depth) => ({ value: { values, children = [], expanded, selected } }) => {
      const cells = shown.flatMap(({ arguments: { cells = [] } = {} }) => (cells.length === 1 ? cells.map((cell) => cellOf(cell, values)) : [{ type: "GtkTreeViewCell", declares: [["direction", { kind: "keyword", value: "row" }]], children: cells.map((cell) => cellOf(cell, values)) }]));
      const states = [...(expanded ? ["expanded"] : []), ...(selected ? ["selected"] : [])];
      const numbers = { ...(children.length && { children: 1 }), ...(isFlat && { flat: 1 }), expander: at, ...(depth && { depth }) };
      return { type: "GtkTreeViewRow", control: { kind: row, numbers }, ...inStates(states), slots: { cells }, children: expanded ? children.map((value) => rowOf(depth + 1)({ value })) : [] };
    };
    const items = rows?.map(rowOf(0));
    const next = filled(node, ["model", "expander-column"], { rows: items, unknown });
    return { ...next, arguments: { ...next.arguments, ...(columns && { columns: titles }) } };
  },

  /** A cell with the picture and the text of two columns of the table of values. */
  icons(node, { row }, rules) {
    const { model, "text-column": text = -1, "markup-column": markup = -1, "pixbuf-column": picture = -1 } = node.arguments;
    if (model === undefined || model === null) return node;
    const { rows, unknown } = modelRows(rules.models, model);
    const taken = ["model", "text-column", "markup-column", "pixbuf-column"];
    if (unknown) return filled(node, taken, { unknown });
    const words = (values) => (markup >= 0 ? [{ type: "GtkLabel", arguments: { label: values[markup], "use-markup": true } }] : text >= 0 ? [values[text]] : []);
    const items = rows.map(({ value: { values, selected } }) => ({
      type: "GtkIconViewItem",
      control: { kind: row, variant: "icons", ...(Number.isFinite(values[picture]?.height) && { numbers: { picture: values[picture].height } }) },
      ...inStates(selected ? ["selected"] : []),
      slots: known({ icon: picture >= 0 ? [{ type: "GtkCellRendererPixbuf", arguments: { pixbuf: values[picture] } }] : undefined, title: words(values).length ? words(values) : undefined }),
    }));
    return filled(node, taken, { rows: items });
  },

  /** The row of a table of values that is chosen, through the renderers of the control, or as the
   * text of an entry. */
  chosen(node, _, rules) {
    const { model, "has-entry": hasEntry, "entry-text-column": text = -1, "displayed-row": path, cells = [] } = node.arguments;
    if (model === undefined || model === null) return node;
    const { rows, unknown } = modelRows(rules.models, model);
    const taken = ["model", "active", "active-id", "id-column", "entry-text-column", "displayed-row", "cells"];
    if (unknown) return filled(node, taken, { unknown });
    const values = rows[path ?? activeRow(rows, node.arguments)]?.value.values;
    if (!values) return filled(node, taken, {});
    return filled(node, taken, { rows: hasEntry && text >= 0 ? [values[text]] : cells.map((cell) => cellOf(cell, values)) });
  },

  /** The rows of an open combo box through the renderers of the control or by one column. The
   * pointer rests on the active one until it moves. */
  choices(node, { row }, rules) {
    const { model, "text-column": text = -1, cells = [] } = node.arguments;
    const taken = ["model", "active", "active-id", "id-column", "text-column", "cells"];
    const { rows, unknown } = modelRows(rules.models, model);
    if (unknown) return filled(node, taken, { unknown });
    const active = activeRow(rows, node.arguments);
    const items = rows.map(({ value: { values } }, at) => ({ type: "GtkComboBoxItem", control: { kind: row, numbers: { cell: 1 } }, ...inStates(at === active ? ["hovered"] : []), slots: { label: text >= 0 ? [values[text]] : cells.map((cell) => cellOf(cell, values)) } }));
    return filled(node, taken, { rows: items });
  },

  /** The rows below an entry that match what is written in it: those that begin with it, in
   * capitals or not, unless a function of the app decides. */
  completed(node, { row }, rules) {
    const { model, "text-column": column = -1, text = "", "match-func": match } = node.arguments;
    const taken = ["model", "text-column", "text", "match-func"];
    const { rows, unknown } = modelRows(rules.models, model);
    const kept = match ? returned(match) : rows?.map(({ value }) => String(value.values[column] ?? "").toLowerCase().startsWith(String(text).toLowerCase()));
    const reason = unknown ?? (Array.isArray(kept) ? undefined : `What the code in match-func of ${node.type} returns is not known`) ?? (kept.includes(true) ? undefined : "No row of the completion matches the text of the entry");
    if (reason) return filled(node, taken, { unknown: reason });
    const items = rows.filter((_, at) => kept[at] === true).map(({ value: { values } }) => ({ type: "GtkTreeViewRow", control: { kind: row, numbers: { flat: 1 } }, slots: { cells: [values[column]] } }));
    return filled(node, taken, { rows: items });
  },

  /** The rows of a model as a plain list, for a control that chooses one by itself. */
  plain(node, _, rules) {
    const { model } = node.arguments;
    if (model === undefined || model === null || Array.isArray(model)) return node;
    const { rows, unknown } = modelRows(rules.models, model);
    if (unknown) return filled(node, ["model"], { unknown });
    return { ...node, arguments: { ...node.arguments, model: rows.map(({ value }) => value) } };
  },
};

/** The place of the active row of a combo box: the one with `active-id`, or `active`. */
function activeRow(rows, { active = -1, "active-id": id, "id-column": ids = -1 }) {
  const named = id === undefined || id === null || ids < 0 ? -1 : rows.findIndex(({ value }) => value.values[ids] === id);
  return named >= 0 ? named : active;
}

/** A renderer with the values that its attributes take from one row. */
function cellOf({ attributes = {}, ...cell }, values) {
  return { ...cell, arguments: { ...cell.arguments, ...Object.fromEntries(Object.entries(attributes).map(([name, column]) => [name, values[column]])) } };
}

/** The list with the rows of its model. */
export function withModelRows(rules, node) {
  const list = own(rules?.lists, node.type);
  return list && node.arguments ? does[list.does](node, list, rules) : node;
}
