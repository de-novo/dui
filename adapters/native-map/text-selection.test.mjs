import assert from "node:assert/strict";
import test from "node:test";
import { controlScreen } from "./controls.mjs";
import { convertNativeStyles } from "./style-facts.mjs";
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

test("Compose and Flutter name a range by its ends, in either order", () => {
  assert.deepEqual(rangesOf({ type: "TextRange", arguments: { start: 4, end: 1 } }), [[1, 4]]);
  assert.deepEqual(rangesOf({ type: "services.TextSelection", arguments: { baseOffset: 0, extentOffset: 2 } }), [[0, 2]]);
  assert.equal(rangesOf({ type: "TextRange", arguments: { index: 2 } }), undefined);
});

const range = (start, end) => ({ type: "TextRange", arguments: { start, end } });
test("a field of Compose shows what its value or its state selects", () => {
  const value = { type: "TextFieldValue", arguments: { text: "Hello", selection: range(0, 2) } };
  const state = { type: "TextFieldState", arguments: { initialText: "Hello", initialSelection: range(0, 2) } };
  for (const given of [{ value }, { state }])
    for (const type of ["TextField", "BasicTextField"]) {
      const { node, textSelection } = screen("compose", { type, arguments: given });
      assert.equal(textSelection?.end.offset, 2, type);
      assert.equal(node.unresolvedStyle, undefined);
    }
});

test("the cursor of a Compose field is known only behind its text", () => {
  const focused = { interactionSource: { type: "MutableInteractionSource", arguments: { isFocused: true } } };
  const field = (at, more) => screen("compose", { type: "TextField", arguments: { value: { type: "TextFieldValue", arguments: { text: "Hello", selection: range(at, at) } }, ...more } });
  assert.equal(field(5, focused).node.unresolvedStyle, undefined);
  assert.match(field(2, focused).node.unresolvedStyle[0].reason, /cursor/);
  assert.equal(field(2).node.unresolvedStyle, undefined);
});

test("a field of Flutter shows its selection while it has the focus", () => {
  const selection = { type: "services.TextSelection", arguments: { baseOffset: 0, extentOffset: 2 } };
  const field = (more) => screen("flutter", { type: "material.TextField", arguments: { controller: { type: "widgets.TextEditingController", arguments: { text: "Hello", selection } }, ...more } });
  assert.equal(field({ focusNode: { type: "widgets.FocusNode", arguments: { hasFocus: true } } }).textSelection?.end.offset, 2);
  assert.equal(field({}).textSelection, undefined);
});

test("the cursor of a Flutter field stands at the end until the application moves it", () => {
  const field = (offset, more) => {
    const selection = { type: "services.TextSelection", arguments: { baseOffset: offset, extentOffset: offset } };
    return screen("flutter", { type: "material.TextField", arguments: { hasFocus: true, controller: { type: "widgets.TextEditingController", arguments: { text: "Ada", selection } }, ...more } }).node;
  };
  assert.equal(field(-1).unresolvedStyle, undefined);
  assert.equal(field(3).unresolvedStyle, undefined);
  assert.match(field(1).unresolvedStyle[0].reason, /cursor/);
  const caretOf = (more) => field(3, more).style?.find(({ property }) => property === "caretColor")?.value.value;
  assert.deepEqual([{}, { cursorColor: "#ff0000" }, { cursorColor: "#ff0000", showCursor: false }, { readOnly: true }, { readOnly: true, showCursor: true }].map(caretOf), [undefined, "#ff0000", "#00000000", "#00000000", undefined]);
});

test("the handles of a Flutter field are those of the controls that it is given", () => {
  const facts = (given) => Object.entries(given).map(([name, value]) => ({ platform: "Flutter", path: `widgets.EditableText.${name}`, value, from: { syntax: "inline", text: "", location } }));
  const handles = (given) => convertNativeStyles(facts(given)).flatMap(({ style, unresolvedStyle }) => (style ? [style.value.value] : [unresolvedStyle.reason]));
  assert.deepEqual(handles({ showSelectionHandles: true, selectionControls: "materialTextSelectionControls" }), ["drops"]);
  assert.deepEqual(handles({ showSelectionHandles: true, selectionControls: "cupertinoTextSelectionHandleControls" }), ["pins"]);
  assert.deepEqual(handles({ showSelectionHandles: true, selectionControls: "desktopTextSelectionControls" }), []);
  assert.deepEqual(handles({ showSelectionHandles: true }), []);
  assert.deepEqual(handles({ showSelectionHandles: false, selectionControls: "materialTextSelectionControls" }), []);
});
