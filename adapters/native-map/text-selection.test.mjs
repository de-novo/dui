import assert from "node:assert/strict";
import test from "node:test";
import { controlScreen } from "./controls.mjs";
import { rangesOf } from "./text-selection.mjs";

const location = { file: "a.swift", line: 1, column: 1 };
const convert = () => ({ style: [], unresolvedStyle: [] });
const screen = (platform, widget) => controlScreen({ platform, location, ...widget }, convert);
const area = (given) => screen("ios", { type: "UIKit.UITextView", arguments: { isFirstResponder: true, ...given } });

test("a range counts UTF-16 units, and the model counts bytes", () => {
  const { node, textSelection } = area({ text: "네 😀 ok", selectedRange: { location: 2, length: 2 } });
  const [text] = node.children;
  assert.deepEqual(textSelection, { start: { node: text.id, offset: 4 }, end: { node: text.id, offset: 8 } });
  const half = area({ text: "네 😀 ok", selectedRange: { location: 3, length: 1 } });
  assert.equal(half.textSelection, undefined);
  assert.match(half.node.unresolvedStyle[0].reason, /not one of the text/);
});

test("a selection goes over the runs of a text", () => {
  const run = (words) => ({ type: "SwiftUICore.Text", arguments: { _: words } });
  const { node, textSelection } = area({ attributedText: [run("Hello "), run("world")], selectedRange: { location: 6, length: 2 } });
  const [, second] = node.children;
  assert.deepEqual([textSelection.start, textSelection.end], [{ node: second.children[0].id, offset: 0 }, { node: second.children[0].id, offset: 2 }]);
});

test("a field without the keyboard shows no selection, and a text view of AppKit does", () => {
  const text = "Hello";
  const range = { location: 0, length: 2 };
  const away = screen("ios", { type: "UIKit.UITextView", arguments: { text, selectedRange: range } });
  assert.deepEqual([away.textSelection, away.node.unresolvedStyle], [undefined, undefined]);
  assert.ok(screen("macos", { type: "AppKit.NSTextView", arguments: { string: text, selectedRanges: [range] } }).textSelection);
});

test("what the model cannot hold is reported", () => {
  const reason = (given) => area({ text: "Hello", ...given }).node.unresolvedStyle[0].reason;
  assert.match(reason({ selectedRanges: [{ location: 0, length: 1 }, { location: 2, length: 1 }] }), /one range/);
  assert.match(reason({ selectedRange: { location: 2, length: 0 } }), /selectedRange/);
});

test("Swift names a range by its ends", () => {
  const selection = (given) => ({ type: "SwiftUI.TextSelection", arguments: given });
  assert.deepEqual(rangesOf(selection({ range: [0, 5] })), [[0, 5]]);
  assert.deepEqual(rangesOf(selection({ ranges: [[0, 1], [2, 4]] })), [[0, 1], [2, 4]]);
  assert.equal(rangesOf(selection({ insertionPoint: 3 })), undefined);
});
