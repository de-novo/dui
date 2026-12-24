import assert from "node:assert/strict";
import { test } from "node:test";
import { convertElement } from "../../scripts/platforms/convert.mjs";
import { controlTree } from "./controls.mjs";

const panel = (title, more, type = "ExpansionPanel") => ({ type: `material.${type}`, arguments: { headerBuilder: { result: title }, body: "Body", ...more } });
const list = (children, more, type = "ExpansionPanelList") =>
  controlTree({ platform: "flutter", type: `material.${type}`, arguments: { children, ...more }, location: { file: "main.dart", line: 1, column: 1 } }, () => ({ style: [], unresolvedStyle: [] }));
/** The panels of each card, an open one with a plus. */
const cards = (node) => node.children.map((card) => card.children.map(({ control, children }) => `${children.find(({ id }) => id === control.slots.header?.[0])?.parts[0].value}${control.state?.includes("expanded") ? "+" : ""}`));

test("closed panels beside each other are one card, and an open one is a card of its own", () => {
  const open = { isExpanded: true };
  assert.deepEqual(cards(list([panel("A"), panel("B"), panel("C")])), [["A", "B", "C"]]);
  assert.deepEqual(cards(list([panel("A"), panel("B"), panel("C", open), panel("D"), panel("E")])), [["A", "B"], ["C+"], ["D", "E"]]);
  assert.deepEqual(cards(list([panel("A", open), panel("B", open)])), [["A+"], ["B+"]]);
});

test("a list with one open panel at most names it by its value", () => {
  const radio = (title, value) => panel(title, { value }, "ExpansionPanelRadio");
  assert.deepEqual(cards(list([radio("A", 1), radio("B", 2)], { initialOpenPanelValue: 2 }, "ExpansionPanelList.radio")), [["A"], ["B+"]]);
  assert.deepEqual(cards(list([radio("A", 1), radio("B", 2)], {}, "ExpansionPanelList.radio")), [["A", "B"]]);
});

test("the header of a panel stays open while the result of its code is not known", () => {
  const [card] = list([panel("A", { headerBuilder: "App.header" })]).children;
  assert.match(card.children[0].unresolvedStyle[0].reason, /headerBuilder/);
});

test("the elevation of the list is that of each card", () => {
  const location = { file: "main.dart", line: 1, column: 1, start: 0, end: 1 };
  const facts = [{ platform: "Flutter", path: "material.ExpansionPanelList.elevation", value: 6, unit: "dp", from: { syntax: "inline", text: "list", location } }];
  const { style, children } = controlTree({ platform: "flutter", type: "material.ExpansionPanelList", arguments: { children: [panel("A"), panel("B", { isExpanded: true })] }, facts, location }, convertElement);
  const elevation = (declared = []) => declared.filter(({ property }) => property === "elevation").map(({ value }) => value.value);
  assert.deepEqual([elevation(style), ...children.map((card) => elevation(card.style))], [[], [6], [6]]);
});
