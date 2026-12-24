import assert from "node:assert/strict";
import { test } from "node:test";

import { controlTree } from "../../adapters/native-map/controls.mjs";
import { convertElement } from "./convert.mjs";

const location = { file: "Main.kt", line: 1, column: 1, start: 0, end: 1 };
const convert = (type, given, more = {}) => controlTree({ platform: "compose", type, arguments: given, location, ...more }, convertElement);
const reasons = (node) => (node.unresolvedStyle ?? []).map(({ reason }) => reason);
const text = (value) => ({ type: "Text", arguments: { text: value } });

/** The words and the symbols in a tree, a nested list for each box with several. */
function shown(node) {
  if (node.kind === "text") return node.parts.map(({ value }) => value).join("");
  if (node.symbol) return node.symbol.name ?? node.symbol;
  const parts = [...Object.values(node.slots ?? {}).flat(), ...(node.children ?? [])].map(shown);
  return parts.length === 1 ? parts[0] : parts;
}
const kids = (node) => (node.children ?? []).map(shown);
const icon = (name) => ({ type: "Icon", arguments: { imageVector: `Icons.Filled.${name}` } });
const item = (label, more = {}) => ({ type: "AppBarScope.clickableItem", arguments: { icon: icon("Edit"), label, ...more } });
const items = [item("One"), item("Two"), item("Three", { enabled: false })];
const tags = (node) => node.children.map(({ tag }) => tag);
const ITEM = "AppBarScope.clickableItem";

test("a row in a bar with more items than its most shows the indicator in the place of the last one", () => {
  for (const type of ["AppBarRow", "AppBarColumn"]) {
    assert.deepEqual(tags(convert(type, { content: items, maxItemCount: 2 })), [ITEM, "AppBarOverflowIndicator"]);
    assert.deepEqual(tags(convert(type, { content: items, maxItemCount: 3 })), [ITEM, ITEM, ITEM]);
    assert.deepEqual(tags(convert(type, { content: items })), [ITEM, ITEM, ITEM]);
  }
  assert.deepEqual(tags(convert("AppBarRow", { content: items, maxItemCount: 1 })), ["AppBarOverflowIndicator"]);
});

test("the number of items that fit counts when it is less than the most", () => {
  assert.deepEqual(tags(convert("AppBarRow", { content: items, maxItemCount: 3, visibleItemCount: 1 })), [ITEM, "AppBarOverflowIndicator"]);
  assert.deepEqual(tags(convert("AppBarRow", { content: items, maxItemCount: 2, visibleItemCount: 3 })), [ITEM, "AppBarOverflowIndicator"]);
  assert.deepEqual(reasons(convert("AppBarRow", { content: items, maxItemCount: "most" })), ["How many items AppBarRow shows is not a number"]);
});

test("the indicator is the one of the app", () => {
  assert.deepEqual(kids(convert("AppBarRow", { content: items, maxItemCount: 1, overflowIndicator: { result: text("More") } })), ["More"]);
});

const state = (type, given) => ({ menuState: { type, arguments: given } });
const open = state("AppBarMenuState", { isShowing: true });

test("the open menu of a row has an entry for each item that does not fit", () => {
  const node = convert("AppBarRow", { content: items, maxItemCount: 2, overflowIndicator: { type: "AppBarOverflowIndicator", arguments: open } });
  const [, held] = node.children;
  const [indicator, layer] = held.children;
  assert.equal(indicator.children[0].tag, "AppBarOverflowIndicator");
  const [menu] = layer.children;
  assert.equal(menu.control.kind, "menu");
  assert.deepEqual(menu.children.map(shown), ["Two", "Three"]);
  assert.deepEqual(menu.children.map(({ control }) => control.state), [undefined, ["disabled"]]);
  const place = Object.fromEntries(layer.style.map(({ property, value }) => [property, value.value]));
  assert.deepEqual(place, { position: "fixed", placementArea: "block-end span-inline-end", placementFallbacks: "flip-inline, flip-block, flip-block flip-inline", placementAnchor: "--overflow-menu", placementMarginTop: 48, placementMarginBottom: 48, placementMarginLeft: 8, placementMarginRight: 8 });
  assert.deepEqual(tags(convert("AppBarRow", { content: items, maxItemCount: 2, ...state("AppBarMenuState", { isShowing: false }) })), [ITEM, "AppBarOverflowIndicator"]);
});

test("an open menu needs to know which items do not fit", () => {
  assert.deepEqual(reasons(convert("AppBarRow", { content: items, ...open })), ["The menu of AppBarRow is open, and the facts do not include how many items fit"]);
});

test("an item of the app has its own entry", () => {
  const custom = (more) => ({ type: "AppBarScope.customItem", arguments: { appbarContent: text("3 of 9"), ...more } });
  const menu = (view) => convert("AppBarRow", { content: [view, items[0]], maxItemCount: 1, ...open }).children[0].children[1].children[0];
  assert.deepEqual(menu(custom({ menuContent: text("Pages") })).children.map(shown), ["Pages", "One"]);
  assert.deepEqual(reasons(menu(custom({})).children[0]), ["What AppBarScope.customItem shows in the menu is not known"]);
});

test("the menu of a button group has the icon of a button before its label", () => {
  const button = (label) => ({ type: "ButtonGroupScope.toggleableItem", arguments: { label, checked: true, icon: icon("Check") } });
  const group = (given) => convert("ButtonGroup", { content: [button("Day"), button("Week")], ...given });
  assert.equal(group({}).children.length, 2);
  const [, held] = group({ visibleItemCount: 1, ...state("ButtonGroupMenuState", { initialIsShowing: true }) }).children;
  assert.equal(held.children[0].children[0].tag, "ButtonGroupDefaults.OverflowIndicator");
  const [entry] = held.children[1].children[0].children;
  assert.deepEqual(Object.keys(entry.control.slots), ["icon", "label"]);
});

const FLOW = "androidx.compose.foundation.layout.FlowLayoutKt.FlowRow";
const words = ["a", "b", "c"].map(text);
const flow = (kind, given, more = {}, type = "FlowRow") => convert(type, { content: words, overflow: { type: `${type}Overflow.${kind}`, arguments: given }, ...more });

test("a flow layout shows the indicator after the last item that fits", () => {
  for (const type of ["FlowRow", "FlowColumn", "ContextualFlowRow", "ContextualFlowColumn"]) {
    assert.deepEqual(kids(flow("expandIndicator", { content: text("+1"), shownItemCount: 2 }, { maxLines: 1 }, type)), ["a", "b", "+1"]);
    assert.deepEqual(kids(flow("expandIndicator", { content: text("+1"), shownItemCount: 3 }, {}, type)), ["a", "b", "c"]);
  }
  assert.deepEqual(kids(flow("expandIndicator", { content: { result: text("+7") }, shownItemCount: 3 }, { itemCount: 10 }, "ContextualFlowRow")), ["a", "b", "c", "+7"]);
  assert.deepEqual(reasons(flow("expandIndicator", { content: text("+1") })), ["How many items of FlowRow fit is not known"]);
});

test("a flow layout that shows all its items offers to show less", () => {
  const both = { expandIndicator: text("more"), collapseIndicator: text("less") };
  assert.deepEqual(kids(flow("expandOrCollapseIndicator", { ...both, shownItemCount: 1 })), ["a", "more"]);
  assert.deepEqual(kids(flow("expandOrCollapseIndicator", { ...both, shownItemCount: 3, minRowsToShowCollapse: 1, minHeightToShowCollapse: { value: 0, unit: "dp" } })), ["a", "b", "c", "less"]);
  assert.deepEqual(reasons(flow("expandOrCollapseIndicator", { ...both, shownItemCount: 3, minRowsToShowCollapse: 2 })), ["Whether FlowRow reaches its minRowsToShowCollapse is not known"]);
});

test("the overflow of a flow layout can be a fact of its style", () => {
  const value = { maxItemsInEachRow: { value: 2 }, maxLines: { value: 1 }, overflow: { value: { type: "FlowRowOverflow.expandIndicator", arguments: { content: text("+1"), shownItemCount: 2 } } } };
  const node = convert("FlowRow", { content: words }, { facts: [{ platform: "Compose", path: FLOW, value, parent: "column", from: { syntax: "inline", text: "row", location } }] });
  assert.deepEqual(kids(node), ["a", "b", "+1"]);
  assert.deepEqual(reasons(node), []);
  assert.ok(node.style.some(({ property }) => property === "maxItemsPerLine"));
});
