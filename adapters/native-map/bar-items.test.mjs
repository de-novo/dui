import assert from "node:assert/strict";
import test from "node:test";
import { barSlots } from "./bar-items.mjs";

const item = (values) => ({ type: "AppKit.NSToolbarItem", arguments: values });
const icon = (name) => item({ image: { type: "NSImage", arguments: { systemSymbolName: name } } });
const roles = (items) => items.map(({ arguments: given }) => given.toolbarRole);

test("neighbors that show only an icon share one piece of glass", () => {
  const { slots } = barSlots({ content: [icon("a"), icon("b"), item({ title: "Text" }), icon("c")] }, "toolbar", { displayMode: ".iconOnly" });
  assert.equal(slots.content.length, 3);
  const [shared, text, alone] = slots.content;
  assert.deepEqual(shared.control, { kind: "button-group", variant: "joined" });
  assert.deepEqual(roles(shared.content), ["joined", "joined"]);
  assert.deepEqual(roles([text, alone]), [undefined, undefined]);
});

test("the labels of a toolbar go when it shows icons only", () => {
  const labelled = item({ label: "Share", title: "Go" });
  const labelOf = (displayMode) => barSlots({ content: [labelled] }, "toolbar", { displayMode }).slots.content[0].arguments.label;
  assert.equal(labelOf(".iconOnly"), undefined);
  assert.equal(labelOf(undefined), "Share");
});

test("a toolbar with a chosen item marks every item as one to choose", () => {
  const items = ["one", "two"].map((itemIdentifier) => item({ itemIdentifier, label: itemIdentifier }));
  const { slots } = barSlots({ content: items }, "toolbar", { selectedItemIdentifier: "two" });
  assert.deepEqual(roles(slots.content), ["selectable", "selectable"]);
  assert.deepEqual(slots.content.map(({ arguments: given }) => given.isSelected), [false, true]);
});

test("SwiftUI puts its tools before the search field, and those for navigation first", () => {
  const button = (title) => ({ type: "SwiftUI.Button", arguments: { _: title } });
  const back = { type: "SwiftUI.ToolbarItem", arguments: { placement: ".navigation", content: button("Back") } };
  const { slots } = barSlots({ trailing: ["field"], scopes: ["All", "Mine"] }, "page", { tools: [back, button("Save")], searchScope: 1 });
  assert.deepEqual(slots.leading.map(({ arguments: given }) => given.title), ["Back"]);
  assert.equal(slots.trailing[0].arguments.title, "Save");
  assert.equal(slots.trailing[1], "field");
  assert.deepEqual(slots.scopes.map(({ arguments: given }) => given.isSelected), [false, true]);
});

test("SwiftUI puts a principal item in the middle", () => {
  const middle = { type: "SwiftUI.ToolbarItem", arguments: { placement: ".principal", content: { type: "SwiftUICore.Text", arguments: { _: "Page" } } } };
  const { slots } = barSlots({}, "page", { tools: [middle] });
  assert.equal(slots.center[0].arguments.view.arguments._, "Page");
  assert.equal(slots.trailing, undefined);
});

test("a window without a title in its bar keeps the items", () => {
  const titled = { title: ["Notes"], subtitle: ["3 notes"], trailing: ["field"] };
  const names = (windowStyle) => Object.keys(barSlots(titled, "page", { windowStyle }).slots);
  assert.deepEqual(names(".hiddenTitleBar"), ["trailing"]);
  assert.deepEqual(names(".titleBar"), ["title", "subtitle", "trailing"]);
});

test("a window whose styles do not name a title has no bar", () => {
  const names = (styleMask) => Object.keys(barSlots({ title: ["Notes"], toolbar: ["bar"], content: ["page"] }, "window", { styleMask }).slots);
  assert.deepEqual(names([".closable"]), ["content"]);
  assert.deepEqual(names(".borderless"), ["content"]);
  assert.deepEqual(names([".titled", ".closable"]), ["title", "toolbar", "content"]);
  assert.deepEqual(names(undefined), ["title", "toolbar", "content"]);
});

test("a toolbar gives the items it names for the middle and for before the title to those places", () => {
  const item = (itemIdentifier, more) => ({ type: "AppKit.NSToolbarItem", arguments: { itemIdentifier, ...more } });
  const bar = { type: "AppKit.NSToolbar", arguments: { centeredItemIdentifiers: ["save"], items: [item("open"), item("back", { isNavigational: true }), item("save"), item("add"), item(".flexibleSpace"), item("find")] } };
  const { slots } = barSlots({ toolbar: [bar] }, "window", {});
  const names = (items) => items.map(({ arguments: given }) => given.itemIdentifier);
  const places = [slots.leading, slots.preceding, slots.center, slots.following, slots.toolbar[0].arguments.items];
  assert.deepEqual(places.map(names), [["back"], ["open"], ["save"], ["add"], ["find"]]);
  assert.equal("centeredItemIdentifiers" in slots.toolbar[0].arguments, false);
});

test("a view of a title bar stands under it unless it names the end", () => {
  const view = (layoutAttribute) => ({ type: "AppKit.NSTitlebarAccessoryViewController", arguments: { layoutAttribute } });
  const { slots } = barSlots({ accessory: [view(".trailing"), view(undefined)] }, "window", {});
  assert.deepEqual([slots.accessory.length, slots.below.length], [1, 1]);
});

test("a group of titles is a row of segments with one chosen", () => {
  const values = { titles: ["Day", "Week"], selectedIndex: 1 };
  const chosen = (more) => barSlots({}, "group", { ...values, ...more }).slots.content.map(({ arguments: given }) => given.isSelected);
  assert.deepEqual(chosen({}), [undefined, true]);
  assert.deepEqual(chosen({ selectionMode: ".momentary" }), [undefined, undefined]);
  const collapsed = barSlots({}, "group", { ...values, controlRepresentation: ".collapsed" });
  assert.equal(collapsed.variant, "collapsed");
  assert.deepEqual(collapsed.slots.content.map(({ arguments: given }) => given.title), ["Week"]);
});

test("a group of items shares glass only between icons", () => {
  const variant = (content) => barSlots({ content }, "group", {}).variant;
  assert.equal(variant([icon("a"), icon("b")]), "items");
  assert.equal(variant([item({ title: "Day" }), item({ title: "Week" })]), "apart");
  assert.equal(variant([]), "apart");
});
