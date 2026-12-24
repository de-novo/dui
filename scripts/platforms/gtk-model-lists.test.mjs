import assert from "node:assert/strict";
import { test } from "node:test";

import { controlTree } from "../../adapters/native-map/controls.mjs";
import { convertElement } from "./convert.mjs";

const location = { file: "window.ui", line: 1, column: 1, start: 0, end: 1 };
const widget = (type, given = {}, more = {}) => ({ type, arguments: given, ...more });
const label = (text) => widget("GtkLabel", { label: text });
const strings = (...words) => widget("GtkStringList", { strings: words });
const factory = (...result) => ({ type: "GtkSignalListItemFactory", result });
const letters = strings("A", "B", "C");
const views = factory(...["A", "B", "C"].map(label));

const wordsOf = ({ kind, parts, children = [] }) => (kind === "text" ? parts[0].value : children.map(wordsOf).join(""));
const reasons = (node) => [...(node.unresolvedStyle ?? []).map(({ reason }) => reason), ...(node.children ?? []).flatMap(reasons)];

/** Each row that a list shows: its kind, what it says of itself and its words. */
function list(type, given) {
  const root = controlTree({ platform: "gtk", ...widget(type, given), location }, convertElement);
  const rows = (root.children ?? []).map((row) => {
    const { kind, variant, state = [], numbers } = row.control ?? {};
    return [kind, wordsOf(row), ...(variant ? [variant] : []), ...state, ...(numbers ? [numbers] : [])];
  });
  return { rows, open: reasons(root), root };
}
const shown = (type, given) => list(type, given).rows.map(([, words, ...states]) => [words, ...states.filter((state) => state !== "view")].join(" "));

test("a list shows a row for each view of its factory, with the selected one", () => {
  const { rows, open } = list("GtkListView", { model: widget("GtkSingleSelection", { model: letters, selected: 1 }), factory: views });
  assert.deepEqual(rows, [["list-row", "A", "view"], ["list-row", "B", "view", "selected"], ["list-row", "C", "view"]]);
  assert.deepEqual(open, []);
  // One row is selected unless the app says none.
  assert.deepEqual(shown("GtkGridView", { model: widget("GtkSingleSelection", { model: letters }), factory: views }), ["A selected", "B", "C"]);
  assert.deepEqual(shown("GtkListView", { model: widget("GtkSingleSelection", { model: letters, autoselect: false }), factory: views }), ["A", "B", "C"]);
  assert.deepEqual(shown("GtkListView", { model: widget("GtkMultiSelection", { model: letters, selection: { result: [0, 2] } }), factory: views }), ["A selected", "B", "C selected"]);
  const items = factory(widget("GtkListItem", { child: label("A") }), widget("GtkListItem", { child: label("B"), selected: true }));
  assert.deepEqual(shown("GtkListView", { factory: items }), ["A", "B selected"]);
});

test("a model of another one changes which rows there are", () => {
  const rows = (model, count) => shown("GtkListView", { model: widget("GtkNoSelection", { model }), factory: factory(...Array.from({ length: count }, (_, at) => label(`${at}`))) }).length;
  assert.equal(rows(widget("GtkSliceListModel", { model: letters, offset: 1 }), 2), 2);
  assert.equal(rows(widget("GtkSliceListModel", { model: strings(..."ABCDEFGHIJKL") }), 10), 10);
  assert.equal(rows(widget("GtkFlattenListModel", { model: widget("GListStore", { items: [letters, letters] }) }), 6), 6);
  assert.equal(rows(widget("GtkFilterListModel", { model: letters, filter: { result: [true, false, true] } }), 2), 2);
  assert.equal(rows(widget("GtkSelectionFilterModel", { model: widget("GtkMultiSelection", { model: letters, selection: { result: [1] } }) }), 1), 1);
  assert.equal(rows({ type: "GtkDirectoryList", arguments: { file: "/tmp" }, result: ["a", "b"] }, 2), 2);
});

const chosen = (model, selected) => list("GtkDropDown", { model, selected }).root.children.map(wordsOf);
test("the rows of a menu follow the order of its model", () => {
  const sorted = (sorter) => widget("GtkSortListModel", { model: letters, sorter });
  assert.deepEqual(chosen(letters, 2), ["C"]);
  assert.deepEqual(chosen(sorted({ type: "GtkCustomSorter", result: [2, 1, 0] }), 0), ["C"]);
  const numbers = (order) => widget("GtkNumericSorter", { expression: { result: [5, 1, 3] }, ...(order && { "sort-order": order }) });
  assert.deepEqual(chosen(sorted(numbers()), 0), ["B"]);
  assert.deepEqual(chosen(sorted(numbers("descending")), 0), ["A"]);
  assert.deepEqual(chosen(widget("GtkMapListModel", { model: letters, "map-func": { result: ["x", "y", "z"].map((string) => widget("GtkStringObject", { string })) } }), 1), ["y"]);
});

test("a table has a row of titles and a cell of each column for each row", () => {
  const column = (title, more) => widget("GtkColumnViewColumn", { title, factory: factory(label(`${title}1`), label(`${title}2`)), ...more });
  const model = widget("GtkSingleSelection", { model: strings("1", "2") });
  const { rows, open } = list("GtkColumnView", { model, columns: [column("A"), column("B"), column("C", { visible: false })] });
  assert.deepEqual(rows, [["table-row", "AB", "header"], ["table-row", "A1B1", "selected"], ["table-row", "A2B2"]]);
  assert.deepEqual(open, []);
  assert.deepEqual(list("GtkColumnView", { model, columns: [column("A"), column("B", { expand: true })] }).rows[1].at(-1), { kept: 0 });
  assert.deepEqual(list("GtkColumnView", { model, columns: [column("A")], sorter: widget("GtkColumnViewSorter", { "primary-sort-column": "A" }) }).open, ["The header of a table has no arrow for the column it is sorted by"]);
});

const renderer = (attributes, type = "GtkCellRendererText") => ({ type, arguments: {}, attributes });
test("a tree shows the rows below an open one", () => {
  const columns = ["Name", "Size"].map((title, at) => widget("GtkTreeViewColumn", { title, cells: [renderer({ text: at })] }));
  const rows = [{ values: ["P", "40"], expanded: true, children: [{ values: ["Q", "70"] }] }, { values: ["R", "1"], children: [{ values: ["S", "2"] }] }];
  const { root, open, rows: [title, first, second] } = list("GtkTreeView", { model: widget("GtkTreeStore", { rows }), columns });
  assert.deepEqual([title, first, second], [["table-row", "NameSize", "tree-header"], ["tree-item", "P40Q70", "expanded", { children: 1, expander: 0 }], ["tree-item", "R1", { children: 1, expander: 0 }]]);
  assert.deepEqual(root.children[1].children.at(-1).control.numbers, { depth: 1, expander: 0 });
  assert.deepEqual(open, []);
  assert.deepEqual(list("GtkTreeView", { model: widget("GtkListStore", { rows: [{ values: ["P", "1"] }] }), columns }).rows[1].at(-1), { expander: 0, flat: 1 });
});

test("the older views read the columns that the app names", () => {
  const model = widget("GtkListStore", { rows: [{ values: ["one", "Tea", "<b>Tea</b>"] }, { values: ["two", "Milk", "<b>Milk</b>"] }] });
  assert.deepEqual(list("GtkIconView", { model, "text-column": 1 }).rows, [["grid-cell", "Tea"], ["grid-cell", "Milk"]]);
  assert.deepEqual(list("GtkIconView", { model, "text-column": 0, "markup-column": 2 }).rows, [["grid-cell", "Tea"], ["grid-cell", "Milk"]]);
  const cells = [renderer({ text: 1 })];
  const words = (type, given) => wordsOf(list(type, { model, ...given }).root);
  assert.equal(words("GtkComboBox", { "active-id": "two", "id-column": 0, cells }), "Milk");
  assert.equal(words("GtkComboBox", { active: 0, cells }), "Tea");
  assert.equal(words("GtkComboBox", { cells }), "");
  assert.equal(words("GtkComboBox", { active: 1, "has-entry": true, "entry-text-column": 1 }), "Milk");
  assert.equal(words("GtkCellView", { "displayed-row": 1, cells }), "Milk");
});

test("a section begins with the view of the factory for headers", () => {
  const model = widget("GtkNoSelection", { model: widget("GtkSortListModel", { model: letters, sorter: { type: "GtkCustomSorter", result: [0, 1, 2] }, "section-sorter": { type: "GtkCustomSorter", result: [0, 2] } }) });
  const { rows, open } = list("GtkListView", { model, factory: views, "header-factory": factory(label("First"), label("Second")) });
  assert.deepEqual(rows.map(([kind, words]) => [kind, words]), [[undefined, "First"], ["list-row", "A"], ["list-row", "B"], [undefined, "Second"], ["list-row", "C"]]);
  assert.deepEqual(open, []);
  assert.deepEqual(list("GtkGridView", { factory: views, "header-factory": factory(label("First")) }).open, ["The titles of the sections of a grid are not converted"]);
});

test("the arrow of a row in a tree follows whether the row is open", () => {
  const row = (given) => widget("GtkTreeExpander", { child: label("A"), "list-row": widget("GtkTreeListRow", given) });
  const { root, open } = list("GtkListView", { factory: factory(row({ expanded: true }), row({ depth: 1 })) });
  const [first, second] = root.children.map(({ children: [expander] }) => expander);
  assert.deepEqual([first.control.state, second.control.state], [["expanded"], undefined]);
  assert.deepEqual([wordsOf(first), wordsOf(second)], ["A", "A"]);
  assert.deepEqual(open, ["The argument depth of GtkTreeExpander is not a known part of the control"]);
});

test("rows that the app's own code decides stay open without its result", () => {
  const why = (type, given) => list(type, given).open;
  assert.deepEqual(why("GtkListView", { model: letters, factory: { type: "GtkBuilderListItemFactory", arguments: { resource: "/row.ui" } } }), ["What the code in factory of GtkBuilderListItemFactory returns is not known"]);
  assert.deepEqual(why("GtkListView", { model: letters, factory: factory(label("A")) }), ["The factory made 1 views for 3 rows"]);
  assert.deepEqual(why("GtkDropDown", { model: widget("GtkFilterListModel", { model: letters, filter: "isShown" }) }), ["What the code in filter of GtkFilterListModel returns is not known"]);
  assert.deepEqual(why("GtkIconView", { model: widget("GtkTreeModelFilter", { "child-model": letters }), "text-column": 0 }), ["The rows that GtkTreeModelFilter gives are not known"]);
});
