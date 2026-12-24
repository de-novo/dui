// The buttons that paste: what an application sets on them.
import assert from "node:assert/strict";
import test from "node:test";
import { controlTree } from "./controls.mjs";

const location = { file: "app", line: 1, column: 1 };
const node = (type, args = {}, ...modifiers) => ({ type, arguments: args, modifiers: modifiers.map(([name, given]) => ({ name, arguments: given })) });
const converted = (...of) => controlTree({ platform: "ios", location, ...node(...of) }, () => ({ style: [], unresolvedStyle: [] }));
const ofUIKit = (settings) => converted("UIKit.UIPasteControl", { configuration: node("UIKit.UIPasteControl.Configuration", settings) });
const styleOf = ({ style }) => Object.fromEntries(style.map(({ property, value }) => [property, value.value]));

test("a paste control has medium corners, and square ones when they are dynamic or fixed", () => {
  const numbers = (settings) => ofUIKit(settings).control.numbers;
  assert.equal(numbers({}), undefined);
  assert.equal(numbers({ cornerStyle: "medium" }), undefined);
  assert.deepEqual(numbers({ cornerStyle: "dynamic" }), { square: 1 });
  assert.deepEqual(numbers({ cornerStyle: "fixed", cornerRadius: 10 }), { radius: 10, square: 1 });
  assert.deepEqual(numbers({ cornerStyle: "capsule", displayMode: "labelOnly" }), { capsule: 1, "label-only": 1 });
});

test("the icon of a paste control stands at the side that the application says", () => {
  assert.deepEqual(["leading", "trailing", "top", "bottom"].map((imagePlacement) => ofUIKit({ imagePlacement }).control.variant), [undefined, "trailing", "top", "bottom"]);
});

test("a paste control takes both of its colors", () => {
  assert.deepEqual(styleOf(ofUIKit({ baseBackgroundColor: "#008080", baseForegroundColor: "#ffdd00" })), { background: "#008080", color: "#ffdd00" });
});

test("SwiftUI says the display, the shape and the color of its paste button by modifiers", () => {
  const button = converted("SwiftUI.PasteButton", {}, ["labelStyle", { _: "iconOnly" }], ["buttonBorderShape", { _: "capsule" }], ["tint", { _: "#008080" }]);
  assert.deepEqual(button.control.numbers, { capsule: 1, "icon-only": 1 });
  assert.equal(styleOf(button).accentColor, "#008080");
  assert.equal(button.unresolvedStyle?.length ?? 0, 0);
});
