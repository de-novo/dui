import assert from "node:assert/strict";
import { test } from "node:test";
import { contentRules } from "./content-rules.mjs";
import { offeredRoom, takenAxes } from "./offered-room.mjs";

const { $offers: rules } = contentRules("macos", "SwiftUI.Sheet").exact;
const view = (type, given = {}, facts) => ({ type, arguments: given, ...(facts && { facts }) });
const axes = (node) => [...takenAxes(node, rules)];
const text = view("SwiftUICore.Text", { _: "A" });
const spacer = view("SwiftUICore.Spacer");

test("a view takes the room on the axes on which it has no size of its own", () => {
  assert.deepEqual(axes(view("SwiftUICore.Color")), ["wide", "high"]);
  assert.deepEqual(axes(view("SwiftUI.List")), ["wide", "high"]);
  assert.deepEqual(axes(view("SwiftUI.TextField")), ["wide"]);
  assert.deepEqual(axes(view("SwiftUI.ScrollView", { content: text })), ["high"]);
  assert.deepEqual(axes(text), []);
});

test("a form takes the room only in its grouped style", () => {
  assert.deepEqual(axes(view("SwiftUI.Form")), []);
  assert.deepEqual(axes(view("SwiftUI.Form", { formStyle: ".grouped" })), ["wide", "high"]);
});

test("a stack takes what its views take, and a spacer takes it along the stack", () => {
  assert.deepEqual(axes(view("SwiftUI.VStack", { content: [text, spacer] })), ["high"]);
  assert.deepEqual(axes(view("SwiftUI.HStack", { content: [text, spacer] })), ["wide"]);
  assert.deepEqual(axes(view("SwiftUI.VStack", { content: [text, view("SwiftUI.Slider")] })), ["wide"]);
});

test("a frame sets the size, or lets a view grow without an end", () => {
  assert.deepEqual(axes(view("SwiftUICore.Color", {}, [{ value: { width: 200 } }])), ["high"]);
  assert.deepEqual(axes(view("SwiftUICore.Text", {}, [{ value: { maxWidth: "infinity" } }])), ["wide"]);
});

test("a view that lies over another does not count", () => {
  assert.deepEqual(axes({ type: "modified", children: [text, view("SwiftUICore.Color")] }), []);
});

test("a sheet that is fitted to its content offers no room", () => {
  const content = [view("SwiftUICore.Color")];
  assert.deepEqual(offeredRoom(content, rules, { sizing: ".page" }), { wide: 1, high: 1 });
  assert.deepEqual(offeredRoom(content, rules, { sizing: ".fitted" }), {});
});

test("a size that is fitted across still offers its height", () => {
  const list = [view("SwiftUI.List")];
  const across = (self) => ({ sizing: view("SwiftUI.PresentationSizing.fitted(horizontal:vertical:)", { self, horizontal: true, vertical: false }) });
  assert.deepEqual(offeredRoom(list, rules, across("page")), { high: 1 });
  assert.deepEqual(offeredRoom(list, rules, across("fitted")), {});
  const sticky = { sizing: view("SwiftUI.PresentationSizing.sticky(horizontal:vertical:)", { self: "page", horizontal: true, vertical: true }) };
  assert.deepEqual(offeredRoom(list, rules, sticky), { wide: 1, high: 1 });
});
