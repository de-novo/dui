import assert from "node:assert/strict";
import test from "node:test";
import { convertWidget } from "../../scripts/platforms/input-proofs.mjs";
import { inColumns } from "./form-rows.mjs";

const toggle = (label) => ({ type: "SwiftUI.Toggle", arguments: { _: label, isOn: true } });
const field = (label) => ({ type: "SwiftUI.TextField", arguments: { _: label, text: "Ada" } });
const form = (style, ...content) => convertWidget("macos", { type: "SwiftUI.Form", arguments: { content }, modifiers: [{ name: "formStyle", arguments: { _: style } }] });
const kinds = ({ content }) => content.map((one) => one.control?.kind ?? one.content);

const access = { read: (node) => node.rows, write: (node, rows) => ({ ...node, rows }) };
const rule = { cell: "text", of: { field: ["name", "label"] } };

test("the title of a field stands in a cell of its own, and a row without one has an empty cell", () => {
  const rows = [{ type: "field", arguments: { label: "Name", text: "Ada" } }, { type: "box" }];
  const { rows: cells, gives } = inColumns({ rows }, rule, access);
  assert.deepEqual(cells, [{ type: "text", content: ["Name"] }, { type: "field", arguments: { text: "Ada" } }, { type: "text", content: [""] }, { type: "box" }]);
  assert.deepEqual(gives, { numbers: { titled: 1 } });
});

test("a form without a title keeps its rows", () => {
  const node = { rows: [{ type: "field", arguments: { text: "Ada" } }, { type: "box" }] };
  assert.equal(inColumns(node, rule, access), node);
});

test("a form in columns has boxes, and the titles of its fields beside them", () => {
  assert.deepEqual(kinds(form("columns", toggle("Wifi"))), ["checkbox"]);
  assert.deepEqual(kinds(form("columns", field("Name"), toggle("Wifi"))), [["Name"], "text-field", [""], "checkbox"]);
});

test("a grouped form has a card for each section and one for the rows between them, and small switches in both", () => {
  const { content, control } = form("grouped", { type: "SwiftUI.Section", arguments: { _: "Net", content: [toggle("Wifi")] } }, toggle("Sound"), field("Name"));
  assert.deepEqual(control.numbers, { sections: 1 });
  assert.deepEqual(content.map((section) => section.control.variant), ["grouped", "grouped"]);
  assert.deepEqual(content.map((section) => kinds(section)), [["list-row"], ["list-row", "list-row"]]);
  const [first, second] = content.map((section) => section.content[0].content[0].control);
  assert.deepEqual([first.kind, first.size, second.kind, second.size], ["switch", "mini", "switch", "mini"]);
});

test("a switch in a grouped form keeps a size of its own", () => {
  const large = { ...toggle("Wifi"), modifiers: [{ name: "controlSize", arguments: { _: "large" } }] };
  assert.equal(form("grouped", large).content[0].content[0].content[0].control.size, "large");
});
