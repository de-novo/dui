import assert from "node:assert/strict";
import { test } from "node:test";
import { styleWord } from "./style-classes.mjs";

test("a style given as its class is the word of the style", () => {
  assert.equal(styleWord("listStyle", { type: "SwiftUI.PlainListStyle" }), "plain");
  assert.equal(styleWord("listStyle", { type: "SwiftUI.DefaultListStyle", arguments: {} }), "automatic");
  assert.equal(styleWord("menuButtonStyle", { type: "SwiftUI.BorderlessButtonMenuButtonStyle" }), "borderlessButton");
});

test("a style with arguments, one of the application and another value stay", () => {
  for (const value of [{ type: "SwiftUI.PageTabViewStyle", arguments: { indexDisplayMode: "never" } }, { type: "App.Card" }, "plain", undefined]) assert.equal(styleWord("tabViewStyle", value), value);
  const other = { type: "SwiftUI.PlainListStyle" };
  assert.equal(styleWord("tint", other), other);
});
