// What code of the application or the platform made: rows, texts and runs.
import assert from "node:assert/strict";
import test from "node:test";
import { controlTree } from "./controls.mjs";

const location = { file: "app", line: 1, column: 1 };
const tree = (platform, type, args) => controlTree({ platform, type, arguments: args, location }, () => ({ style: [], unresolvedStyle: [] }));
const text = (words) => ({ type: "SwiftUICore.Text", arguments: { _: words } });
const words = (node) => (node.kind === "text" ? [node.parts[0].value] : (node.children ?? []).flatMap(words));
const open = (node) => [...(node.unresolvedStyle ?? []).map(({ reason }) => reason), ...(node.children ?? []).flatMap(open)];

test("a loop stands for the rows its closure made, and stays open without them", () => {
  const loop = (more) => ({ type: "SwiftUICore.ForEach", arguments: { _: [1, 2], id: "\\.self", ...more } });
  const list = tree("ios", "SwiftUI.List", { content: loop({ content: [text("One"), text("Two")] }) });
  const [section] = list.children;
  assert.deepEqual(section.children.map(({ control }) => control.kind), ["list-row", "list-row"]);
  assert.deepEqual(open(list), []);
  assert.match(open(tree("ios", "SwiftUICore.ForEach", loop({}).arguments))[0], /argument _ of/);
  assert.match(open(tree("ios", "SwiftUI.List", { _: [1, 2] }))[0], /argument _ of/);
});

test("ticks count only at even distances from end to end", () => {
  const slider = (values) => tree("ios", "SwiftUI.Slider", { value: 2, in: [0, 10], ticks: values.map((value) => ({ type: "SwiftUI.SliderTick", arguments: { _: value } })) });
  assert.equal(slider([0, 5, 10]).control.numbers.tickMarks, 3);
  for (const values of [[0, 2, 10], [5, 10], [0]]) assert.match(open(slider(values))[0], /ticks/);
});

test("on macOS a slider marks its steps, and the marks it is given decide", () => {
  const slider = (given) => tree("macos", "SwiftUI.Slider", { value: 5, in: [0, 10], ...given }).control;
  const ticks = [0, 10].map((value) => ({ type: "SwiftUI.SliderTick", arguments: { _: value } }));
  assert.deepEqual([slider({ step: 5 }).variant, slider({ step: 5 }).numbers.tickMarks], ["ticks", 3]);
  assert.equal(slider({ step: 5, ticks }).numbers.tickMarks, 2);
  assert.equal(slider({}).variant, undefined);
  assert.match(open(tree("macos", "SwiftUI.Slider", { value: 5, in: [0, 10], step: 3 }))[0], /step/);
});

test("a format shows the text it wrote, and without it the value stays open", () => {
  const price = (format) => tree("ios", "SwiftUICore.Text", { _: 12.5, format });
  assert.deepEqual(words(price({ type: "Currency", arguments: { output: "$12.50" } })), ["$12.50"]);
  const unwritten = price({ type: "Currency", arguments: {} });
  assert.deepEqual(words(unwritten), []);
  assert.match(open(unwritten)[0], /format/);
});

test("the pieces of a text join, and a number that nobody wrote as text stays open", () => {
  const say = (...values) => tree("ios", "SwiftUICore.LocalizedStringKey.StringInterpolation", { pieces: values });
  const icon = { type: "SwiftUICore.Image", arguments: { systemName: "star" } };
  const said = say("Order ", { type: "Format", arguments: { output: "7" } }, icon, "!");
  assert.deepEqual(words(said), ["Order 7", "!"]);
  assert.equal(said.children.length, 3);
  assert.match(open(say("Order ", 7))[0], /pieces/);
});

test("a prompt takes the place of the title of a field", () => {
  const field = (more) => words(tree("ios", "SwiftUI.TextField", { _: "Price", text: "", ...more }));
  assert.ok(field({}).includes("Price"));
  assert.ok(!field({ prompt: text("0") }).includes("Price"));
});

test("the runs of a text stand in one line, and an unread document stays open", () => {
  const string = (args) => tree("ios", "UIKit.UILabel", { attributedText: { type: "Foundation.NSAttributedString", arguments: args } });
  const [read] = string({ runs: ["Rain ", { type: "Foundation.NSAttributedString", arguments: { string: "today" } }] }).children;
  assert.deepEqual(read.children[1].style.map(({ property, value }) => [property, value.value]), [["display", "inline"]]);
  assert.match(open(string({ url: "about.rtf" }))[0], /url/);
});

test("a widget that is no control shows its content and names the places it cannot fill", () => {
  const title = tree("compose", "DatePickerDefaults.DatePickerTitle", { displayMode: "DisplayMode.Input" });
  assert.deepEqual(words(title), ["Select date"]);
});

test("a field has the keyboard when the focused value is its own", () => {
  const field = (value) => ({ platform: "ios", type: "SwiftUI.TextField", arguments: { text: "" }, modifiers: [{ name: "focused", arguments: { _: value, equals: "email" } }], location });
  const states = (value) => controlTree(field(value), () => ({ style: [], unresolvedStyle: [] })).control.state ?? [];
  assert.ok(states("email").includes("focused"));
  assert.ok(!states("name").includes("focused"));
});

test("a view over the keyboard shows only while the field has the keyboard", () => {
  const field = (isFirstResponder) => tree("ios", "UIKit.UITextField", { inputAccessoryView: { type: "UIKit.UILabel", arguments: { text: "Done" } }, isFirstResponder });
  assert.ok(words(field(true)).includes("Done"));
  assert.ok(!words(field(false)).includes("Done"));
});

test("a menu shows the entries that its provider gave later, and names the ones it did not give", () => {
  const menu = (args) => tree("ios", "UIKit.UIMenu", { title: "", children: [{ type: "UIKit.UIDeferredMenuElement", arguments: args }] });
  const later = { uncachedProvider: [{ type: "UIKit.UIAction", arguments: { title: "Recent" } }] };
  assert.deepEqual(words(menu(later)), ["Recent"]);
  assert.notDeepEqual(menu({}).children ?? [], []);
});

test("a chosen row of a table is marked by its number", () => {
  const cell = (stringValue) => ({ type: "AppKit.NSTextField", arguments: { stringValue } });
  const table = tree("macos", "AppKit.NSTableView", {
    tableColumns: [{ type: "AppKit.NSTableColumn", arguments: { title: "Name", width: 100 } }],
    rowViews: ["One", "Two"].map((name) => ({ type: "AppKit.NSTableRowView", arguments: { subviews: [cell(name)] } })),
    selectedRow: 1,
  });
  const rows = (node) => [...(node.control?.kind === "table-row" ? [node.control.state ?? []] : []), ...(node.children ?? []).flatMap(rows)];
  assert.deepEqual(rows(table), [[], ["selected"]]);
});

test("a layout is only the reason of the places; without the placed views it stays open", () => {
  const grid = (more) => tree("ios", "UIKit.UICollectionView", { collectionViewLayout: { type: "UIKit.UICollectionViewFlowLayout", arguments: {} }, ...more });
  assert.match(open(grid({}))[0], /collectionViewLayout/);
  assert.ok(!open(grid({ subviews: [{ type: "UIKit.UILabel", arguments: { text: "One" } }] })).some((reason) => /collectionViewLayout/.test(reason)));
});
