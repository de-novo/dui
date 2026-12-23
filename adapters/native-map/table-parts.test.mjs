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

test("an inspector stands beside the view while it is presented", () => {
  const page = (isPresented) => tree({ type: "SwiftUI.List", arguments: { content: ["Row"] }, modifiers: [{ name: "inspector", arguments: { isPresented, content: "Details" } }] });
  assert.equal(page(true).control.kind, "split-view");
  assert.deepEqual(Object.keys(page(true).control.slots), ["trailing-pane"]);
  assert.equal(page(false).control.kind, "list");
});
