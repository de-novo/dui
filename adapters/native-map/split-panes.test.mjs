import assert from "node:assert/strict";
import { test } from "node:test";
import { between } from "./overlays.mjs";
import { searchedPane } from "./split-panes.mjs";

const rule = { placement: "sidebar", into: "sidebar", inset: [9, 10], makes: { controlSize: "large" } };
const list = { type: "SwiftUI.List", arguments: {} };
const view = { type: "SwiftUI.NavigationSplitView", arguments: { sidebar: list } };
const said = (placement, more = {}) => ({ on: "navigation-bar", name: "searchable", arguments: { search: { type: "AppKit.NSSearchField", arguments: { stringValue: "", toolbarRole: "search", placement } }, ...more } });

test("a search field for the sidebar stands over the list there and leaves the bar", () => {
  const { node, said: rest } = searchedPane(view, [said(".sidebar")], rule);
  const [bar, room] = node.arguments.sidebar.children;
  assert.deepEqual(bar.children[0].arguments, { stringValue: "", controlSize: "large" });
  assert.equal(room.children[0], list);
  assert.deepEqual(rest, []);
});

test("what else is said of the bar goes on, and another placement stays with it", () => {
  assert.deepEqual(searchedPane(view, [said("sidebar", { title: "Inbox" })], rule).said[0].arguments, { title: "Inbox" });
  const usual = [said("automatic")];
  assert.deepEqual(searchedPane(view, usual, rule), { node: view, said: usual });
});

test("a bar that turns its room off has none", () => {
  const bar = (applies) => ({ type: "Bar", arguments: { applies } });
  const [first, second] = between(list, { top: [bar(false), bar(true)], inset: [9, 10], insetBy: "applies" }).children;
  assert.equal(first.declares.length, 1);
  assert.equal(second.declares.length, 5);
});
