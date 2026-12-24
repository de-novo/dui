import assert from "node:assert/strict";
import test from "node:test";
import { tabs } from "./tab-pages.mjs";

const page = (title, more = {}) => ({ type: "Page", arguments: { title, content: `${title} content`, ...more } });
const group = (title, children) => ({ type: "Group", arguments: { title, children } });
const rule = {
  type: "Page", same: ["Group", "Search"], selected: "chosen", by: ["title"], search: { type: "Search" }, accessory: "above",
  groups: ["Group"], group: "children", split: ["Group"], sidebar: { when: { wide: true }, items: "rows", parts: { header: "top" } },
};
const read = (pages, given = {}) => {
  const found = { slots: {} };
  return tabs(found, pages, { rule, given }) === false ? undefined : found.slots;
};
const titles = (items) => items.map(({ arguments: { title } }) => title);

test("a bar shows its first page, its accessory and the search apart", () => {
  const { "tab-bar": [bar], content } = read([page("One"), { type: "Search", arguments: { title: "Find" } }], { above: "Playing" });
  assert.deepEqual(titles(bar.content), ["One"]);
  assert.equal(bar.content[0].arguments.isSelected, true);
  assert.deepEqual([titles(bar.slots.search), bar.slots.accessory, content], [["Find"], ["Playing"], ["One content"]]);
  assert.equal(read([page("One")], { above: "Playing", isAccessoryEnabled: false })["tab-bar"][0].slots.accessory, undefined);
});

test("a sidebar shows a heading over the pages of a group", () => {
  const pages = [page("One"), group("More", [page("Two"), page("Three")])];
  const { sidebar: [sidebar], content } = read(pages, { wide: true, chosen: "Three", top: "Header" });
  assert.deepEqual(titles(sidebar.content), ["One", "More", "Two", "Three"]);
  assert.deepEqual(sidebar.content.map(({ control }) => control.variant ?? control.state?.[0]), [undefined, "section", undefined, "selected"]);
  assert.deepEqual([sidebar.slots.header[0].content, content], [["Header"], ["Three content"]]);
});

test("a group only the sidebar can show stays open in a bar", () => {
  assert.equal(read([group("More", [page("Two")])]), undefined);
});

test("the application gives the row of a page another content", () => {
  const rows = [{ type: "Row", arguments: { content: page("One"), contentConfiguration: "own", accessories: ["New"] } }];
  const { sidebar: [sidebar] } = read([page("One")], { wide: true, rows });
  assert.deepEqual(sidebar.content[0].arguments, { contentConfiguration: "own", accessories: ["New"] });
});
