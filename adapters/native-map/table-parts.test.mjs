import assert from "node:assert/strict";
import { test } from "node:test";
import { controlTree } from "./controls.mjs";
import { sectionNumbers } from "./table-parts.mjs";

const [row, title] = ["list-row", "list-section-header"];
const place = { file: "a.swift", line: 1, column: 1 };
const tree = (widget) => controlTree({ platform: "ios", location: place, ...widget }, () => ({}));
const cell = (text, more = {}) => ({ type: "UIKit.UITableViewCell", arguments: { text, ...more } });

test("a line follows every row of a plain table", () => {
  assert.deepEqual(sectionNumbers([row, row, title, row], "plain"), [{ line: 1 }, { line: 1 }, { below: 1 }, { line: 1 }]);
});

test("a section of a grouped table has two ends, and no line after its last row", () => {
  assert.deepEqual(sectionNumbers([title, row, row, title, row], "grouped"), [
    {},
    { line: 1, first: 1 },
    { last: 1 },
    { below: 1 },
    { first: 1, last: 1 },
  ]);
  assert.deepEqual(sectionNumbers([row], "inset-grouped", false), [{ bare: 1, first: 1, last: 1, untitled: 1 }]);
});

test("the rows of a table that is edited are edited, each in its own way", () => {
  const { children } = tree({ type: "UIKit.UITableView", arguments: { isEditing: true, subviews: [cell("Ada"), cell("Bob", { editingStyle: "none" }), cell("Cid", { isEditing: false })] } });
  assert.deepEqual(children.map(({ control }) => control.numbers), [{ line: 1, editing: 1, delete: 1 }, { line: 1, editing: 1 }, { line: 1 }]);
});

test("a table controller that is edited edits its table", () => {
  const table = (more) => ({ type: "UIKit.UITableView", arguments: { subviews: [cell("Ada"), { type: "UIKit.UITableViewHeaderFooterView", arguments: {} }], ...more } });
  const controller = (view, more) => tree({ type: "UIKit.UITableViewController", arguments: { isEditing: true, view, ...more } });
  const rowIn = (node) => (node.control?.kind === "list-row" ? node : (node.children ?? []).map(rowIn).find(Boolean));
  assert.equal(rowIn(controller(table())).control.numbers.editing, 1);
  assert.equal(rowIn(controller(table({ isEditing: false }))).control.numbers.editing, undefined);
  assert.equal(rowIn(controller(undefined, { subviews: [cell("Ada")] })).control.numbers.delete, 1);
  assert.equal(JSON.stringify(controller(table())).includes("isEditing"), false);
});

test("what a row says about its look is stronger than what its table says", () => {
  const { children } = tree({ type: "UIKit.UITableView", arguments: { style: "grouped", subviews: [{ type: "Row", control: { kind: row, variant: "form" }, content: [] }] } });
  assert.equal(children[0].control.variant, "form");
});

test("an accessory shows by whether its row is edited", () => {
  const accessory = (name, displayed) => ({ type: `UIKit.UICellAccessory.${name}`, arguments: displayed ? { displayed } : {} });
  const hidden = (isEditing) => {
    const { children } = tree({ type: "UIKit.UICollectionViewListCell", arguments: { isEditing, accessories: [accessory("checkmark", "whenEditing"), accessory("disclosureIndicator", "whenNotEditing"), accessory("multiselect")] } });
    const byName = Object.fromEntries(children.map((one) => [one.tag.split(".").at(-1), one.style?.findLast(({ property }) => property === "display")?.value.value === "none"]));
    return Object.keys(byName).filter((name) => byName[name]).sort();
  };
  assert.deepEqual(hidden(false), ["checkmark", "multiselect"]);
  assert.deepEqual(hidden(true), ["disclosureIndicator"]);
});

test("a list of SwiftUI has the letters its sections give for the index", () => {
  const section = (title, letter) => ({ type: "SwiftUI.Section", arguments: { _: title, content: ["Row"] }, modifiers: [{ name: "sectionIndexLabel", arguments: { _: letter } }] });
  const list = (...content) => tree({ type: "SwiftUI.List", arguments: { content } });
  const { control, children } = list(section("Ada", "A"), section("Bo", null));
  const [letter] = children.filter(({ id }) => control.slots.index.includes(id));
  assert.equal(letter.parts[0].value, "A");
  assert.equal(control.slots.index.length, 1);
  assert.equal(list(section("Bo", null)).control.slots, undefined);
});

test("rows of a list on iOS that stand in no section are a section without a title", () => {
  const section = { type: "SwiftUI.Section", arguments: { _: "Fruit", content: ["Fig"] } };
  const { control, children } = tree({ type: "SwiftUI.List", arguments: { content: ["Tea", "Milk", section, "Rice"] }, modifiers: [{ name: "listStyle", arguments: { _: "sidebar" } }] });
  assert.deepEqual([control.variant, control.numbers], ["inset-grouped", { sections: 1 }]);
  assert.deepEqual(children.map((one) => one.control.kind), Array(3).fill("list-section"));
  assert.deepEqual(children.map((one) => Object.keys(one.control.slots ?? {})), [[], ["title"], []]);
  assert.equal(children[0].children.length, 2);
  assert.equal(tree({ platform: "macos", type: "SwiftUI.List", arguments: { content: ["Tea"] } }).children[0].control.kind, "list-row");
});

test("an inspector stands beside the view while it is presented", () => {
  const page = (isPresented) => tree({ type: "SwiftUI.List", arguments: { content: ["Row"] }, modifiers: [{ name: "inspector", arguments: { isPresented, content: "Details" } }] });
  assert.equal(page(true).control.kind, "split-view");
  assert.deepEqual(Object.keys(page(true).control.slots), ["trailing-pane"]);
  assert.equal(page(false).control.kind, "list");
});

// NSHostingView of macOS 26.5: 8 points between a view and its bar, none between two texts, and
// beside one text a distance that follows its font (4.7 at 13 points, 10.3 at 30).
test("a bar in the safe area takes room from the view, with the space of the platform", () => {
  const [text, image] = [{ type: "SwiftUICore.Text", arguments: { _: "Ada" } }, { type: "SwiftUICore.Image", arguments: { systemName: "star" } }];
  const held = (view, content, more) => tree({ ...view, modifiers: [{ name: "safeAreaInset", arguments: { edge: "bottom", content, ...more } }] });
  const gap = ({ children: [{ style }] }) => style.find(({ property }) => property === "gap").value.value;
  assert.equal(gap(held(image, image)), 8);
  assert.equal(gap(held(text, text)), 0);
  assert.equal(gap(held(text, image, { edge: "leading" })), 8);
  const given = held(text, image, { spacing: 3 });
  assert.deepEqual([gap(given), given.unresolvedStyle], [3, undefined]);
  assert.match(held(text, image).unresolvedStyle[0].reason, /safeAreaInset without spacing/);
});

test("a row that holds others is followed by them while it is open", () => {
  const text = (words) => ({ type: "SwiftUICore.Text", arguments: { _: words } });
  const group = (given) => ({ type: "SwiftUI.DisclosureGroup", arguments: given });
  const inner = group({ label: text("Pear"), isExpanded: true, content: [text("Seed")] });
  const list = { type: "SwiftUI.List", arguments: { content: [group({ _: "Fruit", isExpanded: true, content: [text("Apple"), inner] }), group({ _: "Nuts", content: [text("Hidden")] })] } };
  const [section] = tree(list).children;
  const open = ["expanded"];
  assert.deepEqual(section.children.map(({ control: { numbers, state } }) => [numbers, state]), [
    [{ children: 1 }, open],
    [{ depth: 1 }, undefined],
    [{ depth: 1, children: 1 }, open],
    [{ depth: 2 }, undefined],
    [{ children: 1 }, undefined],
  ]);
});

test("the data of a list tells which of its rows hold others", () => {
  const text = (words) => ({ type: "SwiftUICore.Text", arguments: { _: words } });
  const data = [{ id: 1, inner: [{ id: 3 }] }, { id: 2 }];
  const numbers = ({ children: [section] }) => section.children.map(({ control }) => control.numbers);
  const list = (given) => tree({ type: "SwiftUI.List", arguments: { children: "\\Entry.inner", rowContent: [text("Fruit"), text("Milk")], ...given } });
  assert.deepEqual(numbers(list({ _: data })), [{ children: 1 }, undefined]);
  // Without the data of each row it stays open which ones do.
  const short = list({ _: data.slice(1) });
  assert.deepEqual(numbers(short), [undefined, undefined]);
  assert.match(JSON.stringify(short), /children/);
  const group = tree({ type: "SwiftUI.List", arguments: { content: [{ type: "SwiftUI.OutlineGroup", arguments: { _: data, children: "inner", content: [text("Fruit"), text("Milk")] } }] } });
  assert.deepEqual(numbers(group), [{ children: 1 }, undefined]);
});
