import assert from "node:assert/strict";
import { test } from "node:test";

import { convertWidget } from "../../adapters/native-map/proof-host.mts";

const text = (data) => ({ type: "widgets.Text", arguments: { data } });
const converted = (type, given) => convertWidget("flutter", { type, arguments: given });
/** The words in a part of the short form of a model, in their order. */
const words = (value) => (typeof value === "string" ? [value] : Array.isArray(value) ? value.flatMap(words) : value ? words(value.content ?? []).concat(Object.values(value.slots ?? {}).flatMap(words)) : []);
const open = (value) => (value && typeof value === "object" ? [...(value.open ?? []), ...Object.entries(value).flatMap(([name, inner]) => (name === "open" ? [] : open(inner)))] : []);

test("a list has as many views of its builder as it counts items", () => {
  const itemBuilder = { result: [text("One"), text("Two"), text("Three")] };
  for (const type of ["material.ReorderableListView", "widgets.ReorderableList", "material.CarouselView"]) {
    assert.deepEqual(words(converted(type, { itemBuilder, itemCount: 2 })), ["One", "Two"], type);
    assert.deepEqual(words(converted(type, { itemBuilder })), ["One", "Two", "Three"], type);
  }
});

test("without what the builder returned the argument is open", () => {
  assert.deepEqual(open(converted("widgets.AnimatedList", { itemBuilder: "_build" })), ["What the code in itemBuilder of widgets.AnimatedList returns is not known"]);
});

test("the views of a builder stand in the place of the image", () => {
  const image = { type: "widgets.AssetImage", arguments: { assetName: "a.png" } };
  assert.deepEqual(converted("widgets.Image", { image, errorBuilder: { result: text("No picture") } }), convertWidget("flutter", text("No picture")));
  assert.equal(converted("widgets.Image", { image }).image, "a.png");
});

test("an overlay shows its entries over each other, and nothing below an opaque one", () => {
  const entry = (data, opaque) => ({ type: "widgets.OverlayEntry", arguments: { builder: { result: text(data) }, opaque } });
  const shown = converted("widgets.Overlay", { initialEntries: [entry("One", false), entry("Two", true), entry("Three", false)] });
  assert.deepEqual(words(shown), ["Two", "Three"]);
  assert.equal(shown.content.length, 2);
});

test("the overlay of a portal or a menu shows while the controller says so", () => {
  for (const [type, builder, state] of [["widgets.OverlayPortal", "overlayChildBuilder", "isShowing"], ["widgets.RawMenuAnchor", "overlayBuilder", "isOpen"]]) {
    const at = (value) => words(converted(type, { child: text("Under"), [builder]: { result: text("Over") }, controller: { type: "Controller", arguments: { [state]: value } } }));
    assert.deepEqual([at(true), at(false)], [["Under", "Over"], ["Under"]], type);
  }
});

test("a tree writes the text of each node with a row, and its builder makes other rows", () => {
  const node = (content, children = [], expanded = false) => ({ type: "widgets.TreeSliverNode", arguments: { content, children, expanded } });
  const tree = [node("A", [node("A1"), node("A2")], true), node("B", [node("B1")])];
  const rows = converted("widgets.TreeSliver", { tree });
  assert.deepEqual(rows.content.map((row) => row.content.at(-1)), ["A", "A1", "A2", "B"]);
  assert.deepEqual(rows.content.map((row) => row.content[0].content?.length ?? 0), [1, 0, 0, 1]);
  assert.deepEqual(words(converted("widgets.TreeSliver", { tree, treeNodeBuilder: { result: [text("Mine")] } })), ["Mine"]);
});

test("the error that a form field builds is its supporting text", () => {
  const { control, slots } = converted("material.TextFormField", { decoration: { type: "material.InputDecoration", arguments: { helperText: "Help" } }, errorBuilder: { result: text("Too short") } });
  assert.deepEqual([control.state, words(slots["supporting-text"])], [["error"], ["Too short"]]);
});

test("what the foreground builder returns is the content of the button", () => {
  const style = { type: "material.ButtonStyle", arguments: { foregroundBuilder: { result: text("Loading") } } };
  assert.deepEqual(words(converted("material.TextButton", { child: text("Send"), style })), ["Loading"]);
});

test("the tab that is active fills the scaffold", () => {
  assert.deepEqual(words(converted("cupertino.CupertinoTabScaffold", { tabBuilder: { result: text("Second") } })), ["Second"]);
});
