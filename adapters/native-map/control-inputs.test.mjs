import assert from "node:assert/strict";
import test from "node:test";
import { convertElement } from "../../scripts/platforms/convert.mjs";
import { controlScreen } from "./controls.mjs";

const location = { file: "Screen.swift", line: 1, column: 1, start: 0, end: 1 };
const atRow = { ...location, line: 9, start: 90, end: 99 };
const screen = (view) => controlScreen({ platform: "ios", location, ...view }, convertElement).node;
const list = (content) => screen({ type: "SwiftUI.List", arguments: { content } });
const text = (value) => ({ type: "SwiftUICore.Text", arguments: { _: value } });

test("a malformed child does not take a row or an id from its neighbours", () => {
  const good = [text("A"), text("B")];
  for (const bad of [false, [], {}, { type: 23 }, { type: ["Widget"] }]) {
    const result = list([good[0], bad, good[1]]);
    assert.deepEqual(result.children, list(good).children);
    assert.deepEqual(result.unresolvedStyle.map((entry) => entry.location), [location]);
  }
});

test("a malformed disclosure label reports its source without inventing a row", () => {
  const result = list([{ type: "SwiftUI.DisclosureGroup", arguments: { label: { type: {}, location: atRow } } }]);
  assert.equal(result.children, undefined);
  assert.deepEqual(result.unresolvedStyle.map((entry) => entry.location), [atRow]);
});

test("invalid slot content is diagnosed without dangling ids or lost text", () => {
  const view = (title) => screen({ control: { kind: "list-row" }, slots: { title }, unread: ["previous"] });
  const item = view(["A", { location: atRow }, "B"]);
  const good = view(["A", "B"]);
  assert.deepEqual(item.children, good.children);
  assert.deepEqual(item.control.slots, good.control.slots);
  assert.deepEqual(item.unresolvedStyle.map((entry) => entry.location), [atRow, location]);
  assert.deepEqual(item.unresolvedStyle.slice(1), good.unresolvedStyle);
});

test("an untyped form title leaves the source field without a fabricated title", () => {
  const field = { type: "SwiftUI.TextField", arguments: { _: {}, text: "Ada" }, location: atRow };
  const item = screen({ platform: "macos", type: "SwiftUI.Form", arguments: { formStyle: "columns", content: [field] } });
  assert.deepEqual(item.children.map((child) => child.tag), ["SwiftUI.TextField"]);
  assert.deepEqual(item.children[0].unresolvedStyle.map((entry) => entry.location), [atRow]);
});
