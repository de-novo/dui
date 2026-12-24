import assert from "node:assert/strict";
import test from "node:test";
import { convertWidget } from "../../scripts/platforms/input-proofs.mjs";
import { dressOf } from "./row-dress.mjs";

const said = (name, args) => ({ name, arguments: args });
const text = (title, ...modifiers) => ({ type: "SwiftUICore.Text", arguments: { _: title }, modifiers });
const list = (...content) => convertWidget("macos", { type: "SwiftUI.List", arguments: { content } }).content;

test("lines are hidden at the edges that the app names, both without a name", () => {
  assert.deepEqual(dressOf({ listRowSeparator: "hidden" }).numbers, { "no-line-above": 1, "no-line-below": 1 });
  assert.deepEqual(dressOf({ listRowSeparator: "Visibility.hidden", listRowSeparatorEdges: "bottom" }).numbers, { "no-line-below": 1 });
  assert.deepEqual(dressOf({ listRowSeparator: "visible" }), { slots: {}, numbers: {}, unread: {} });
});

test("a value that says nothing known stays unread", () => {
  assert.deepEqual(dressOf({ listRowSeparator: "maybe", listRowBackground: "LinearGradient" }).unread, { listRowSeparator: "maybe", listRowBackground: "LinearGradient" });
});

test("the guides of a row are where its line begins and ends", () => {
  const [row] = list(text("A", said("alignmentGuide", { _: "listRowSeparatorLeading", result: 40 }), said("alignmentGuide", { _: "listRowSeparatorTrailing", result: 60 })));
  assert.deepEqual(row.control.numbers, { "line-start": 40, "line-end": 60 });
});

test("a section says the view behind each of its rows, and a row its own", () => {
  const green = { type: "SwiftUICore.Text", arguments: { _: "G" } };
  const section = { type: "SwiftUI.Section", arguments: { content: [text("A"), text("B", said("listRowBackground", { _: green }))] }, modifiers: [said("listRowBackground", { _: "#ff0000" })] };
  const [{ content: [first, second] }] = list(section);
  assert.equal(first.slots.background[0].style.background, "#ff0000");
  assert.deepEqual(second.slots.background[0].content, ["G"]);
});

test("a badge is as strong as its row or its list says", () => {
  const rows = list(text("A", said("badge", { _: 3 })), text("B", said("badge", { _: 4 }), said("badgeProminence", { _: "increased" })), text("C", said("badge", { _: 0 }), said("badgeProminence", { _: "decreased" })));
  assert.deepEqual(rows.map((row) => row.slots?.badge), [["3"], ["4"], undefined]);
  assert.deepEqual(rows.map((row) => row.control.numbers), [undefined, { prominentBadge: 1 }, undefined]);
});
