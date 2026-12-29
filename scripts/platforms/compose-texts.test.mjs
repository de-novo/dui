import assert from "node:assert/strict";
import { test } from "node:test";

import { controlScreen } from "../../adapters/native-map/controls.mts";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";
import { convertWidget } from "../../adapters/native-map/proof-host.mts";

const location = { file: "Main.kt", line: 1, column: 1, start: 0, end: 1 };
const converted = (type, given, more) => convertWidget("compose", { type, arguments: given, ...more });
const tree = (type, given) => controlScreen({ platform: "compose", type, arguments: given, location }, convertElement).node;
const words = (value) => (typeof value === "string" ? value : [...(value.content ?? []), ...Object.values(value.slots ?? {}).flat()].map(words).join(""));
const styled = (path, value, start, end) => ({ type: "AnnotatedString.Range", arguments: { item: { facts: [{ platform: "Compose", path, value, from: { syntax: "inline", text: "SpanStyle", location } }] }, start, end } });

test("the name of a resource is not its text", () => {
  for (const type of ["stringResource", "pluralStringResource", "stringArrayResource"]) {
    assert.deepEqual(converted("Text", { text: { type, arguments: { id: "R.string.files" } } }).content[0].open, [`The argument id of ${type} is not converted`]);
    assert.equal(words(converted("Text", { text: { type, arguments: { id: "R.string.files" }, result: "3 files" } })), "3 files");
    assert.equal(words(converted("Text", { text: { type, arguments: { id: "Files" } } })), "Files");
  }
});

test("a text has what its builder appended, in the line", () => {
  const append = (given) => ({ type: "AnnotatedString.Builder.append", arguments: given });
  const text = (builder) => converted("Text", { text: { type: "buildAnnotatedString", arguments: { builder } } });
  assert.equal(words(text({ result: ["Hello ", append({ text: "world" }), append({ text: "one two three", start: 3, end: 7 })] })), "Hello world two");
  assert.deepEqual(text("code").content[0].open, ["What the code in builder of buildAnnotatedString returns is not known"]);
});

test("a style of an annotated string holds in its range", () => {
  const spanStyles = [styled("androidx.compose.ui.text.SpanStyle.color", [255, 0, 0, 255], 0, 5), styled("androidx.compose.ui.text.SpanStyle.color", [0, 0, 255, 255], 3, 8)];
  const { children } = tree("Text", { text: { type: "AnnotatedString", arguments: { text: "Hello world", spanStyles } } }).children[0];
  const colorOf = ({ style = [] }) => style.findLast(({ property }) => property === "color")?.value.value;
  assert.deepEqual(children.map((run) => [run.kind === "text" ? run.parts[0].value : run.children[0].parts[0].value, colorOf(run)]), [["Hel", "#ff0000ff"], ["lo", "#0000ffff"], [" wo", "#0000ffff"], ["rld", undefined]]);
});

test("content stands in the line of a text, in a box of the size of its placeholder", () => {
  const sp = (value) => ({ value, unit: "sp" });
  const place = { type: "appendInlineContent", arguments: { id: "icon", alternateText: "[icon]" } };
  const text = { type: "buildAnnotatedString", arguments: { builder: { result: ["Tap ", place, " to go on"] } } };
  const icon = (align) => ({ type: "InlineTextContent", arguments: { placeholder: { type: "Placeholder", arguments: { width: sp(20), height: sp(16), placeholderVerticalAlign: align } }, children: { result: { type: "Icon", arguments: { imageVector: "Icons.Default.Add" } } } } });
  const [, box] = converted("Text", { text, inlineContent: { icon: icon("PlaceholderVerticalAlign.TextTop") } }).content[0].content;
  assert.deepEqual([box.style.width, box.style.height, box.style.verticalAlign, box.content.length], [20, 16, "text-top", 1]);
  assert.equal(words(converted("Text", { text, inlineContent: {} })), "Tap [icon] to go on");
  assert.deepEqual(converted("Text", { text, inlineContent: { icon: icon("PlaceholderVerticalAlign.Center") } }).open, ["The argument inlineContent of Text is not a known part of the control"]);
});

test("a field shows its text as the app's transformation gives it", () => {
  const state = { type: "TextFieldState", arguments: { text: "5551234" } };
  for (const type of ["BasicTextField", "TextField"]) {
    assert.equal(words(converted(type, { state, outputTransformation: { result: "555-1234" } })), "555-1234", type);
    assert.equal(words(converted(type, { state })), "5551234", type);
  }
  assert.equal(words(converted("BasicTextField", { state, decorator: { result: { type: "Row", children: ["No. ", "5551234"] } } })), "No. 5551234");
});

test("the selected text of a field or of a container is selected on the screen", () => {
  const selection = { type: "TextRange", arguments: { start: 1, end: 3 } };
  const field = converted("BasicTextField", { value: { type: "TextFieldValue", arguments: { text: "Hello", selection } } });
  assert.deepEqual([field.textSelection.start.offset, field.textSelection.end.offset], [1, 3]);

  const texts = ["Hello", "world"].map((text) => ({ type: "Text", arguments: { text } }));
  const selectedIn = (type, given) => converted("SelectionContainer", { content: texts, state: { type, arguments: given } });
  const expected = { start: { node: "root.0.0", offset: 3 }, end: { node: "root.1.0", offset: 2 } };
  assert.deepEqual(selectedIn("SelectionState", { selection: { type: "TextRange", arguments: { start: 3, end: 7 } } }).textSelection, expected);
  assert.deepEqual(selectedIn("SelectionState.select", { range: { type: "TextRange", arguments: { start: 3, end: 7 } } }).textSelection, expected);
  assert.deepEqual(selectedIn("rememberSelectionState", { selectedTexts: ["lo", "wo"] }).textSelection, expected);
  assert.deepEqual(selectedIn("rememberSelectionState", {}).textSelection, undefined);
  assert.deepEqual(selectedIn("SelectionState", { selectedTexts: ["l"] }).open, ["The selected range is not one of the text that is shown"]);
});
