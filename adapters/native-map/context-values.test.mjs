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
