// Where a scroll view starts, and what is reported when it cannot be said.
import assert from "node:assert/strict";
import { test } from "node:test";
import { controlTree } from "./controls.mjs";

const location = { file: "List.swift", line: 1, column: 1 };
const n = (type, given = {}, more = {}) => ({ type, arguments: given, ...more });
const row = (id) => n("SwiftUICore.Text", { _: `Row ${id}` }, { modifiers: [{ name: "id", arguments: { _: id } }] });
const view = (given, ...content) => n("SwiftUI.ScrollView", { content }, { modifiers: [{ name: "scrollPosition", arguments: given }] });
const converted = (widget, platform = "ios") => controlTree({ platform, location, ...widget }, () => ({}));
const styleOf = ({ style = [] }) => Object.fromEntries(style.map(({ property, value }) => [property, value.value]));
const reported = ({ unresolvedStyle = [] }) => unresolvedStyle.map(({ reason }) => reason);

test("an id that no view in the scroll view has is reported", () => {
  const tree = converted(view({ id: 7 }, row(1)));
  assert.deepEqual(reported(tree), ["What scrollPosition does to SwiftUI.ScrollView is not converted"]);
  assert.deepEqual(styleOf(tree.children[0]), {});
});

test("the views of a scroll view inside belong to that one", () => {
  const tree = converted(view({ id: 2 }, n("SwiftUI.ScrollView", { content: [row(2)] }), row(2)));
  assert.deepEqual(styleOf(tree.children[0].children[0]), {});
  assert.deepEqual(styleOf(tree.children[1]), { initialScrollTarget: "nearest", scrollSnapAlign: "end end" });
});

test("without an id the scroll view stays at its start", () => {
  const tree = converted(view({ id: null, anchor: ".center" }, row(1)));
  assert.deepEqual([reported(tree), styleOf(tree), styleOf(tree.children[0])], [[], {}, {}]);
});

test("words that the platform does not have are reported", () => {
  const strange = [{ id: 1, anchor: ".middle" }, { _: n("SwiftUICore.ScrollPosition", { edge: ".middle" }) }, { _: n("SwiftUICore.ScrollPosition", { page: 2 }) }];
  for (const given of strange) assert.equal(reported(converted(view(given, row(1)))).length, 1, JSON.stringify(given));
});

test("an offset counts from the content, and the inset before it is part of what scrolls", () => {
  const facts = [{ path: "UIKit.UIScrollView.contentInset", value: { top: { value: 20, unit: "pt" } } }];
  const scroll = (y, more) => converted(n("UIKit.UIScrollView", { contentOffset: { x: 0, y } }, more));
  assert.deepEqual(styleOf(scroll(-20, { facts })), { initialScrollOffsetX: 0, initialScrollOffsetY: 0 });
  assert.deepEqual(styleOf(scroll(30, { facts })), { initialScrollOffsetX: 0, initialScrollOffsetY: 50 });
  // Empty space before the content.
  assert.deepEqual(reported(scroll(-20)), ["What contentOffset does to UIKit.UIScrollView is not converted"]);
});

test("the other settings of a scroll view stay as they are", () => {
  const config = n("SwiftUI._ScrollViewConfig", { contentOffset: { x: 0, y: 75 }, isScrollEnabled: false });
  const tree = converted(n("SwiftUI._ScrollView", { config }), "macos");
  assert.deepEqual(styleOf(tree), { initialScrollOffsetX: 0, initialScrollOffsetY: 75 });
  assert.equal(reported(tree).length, 1);
});
