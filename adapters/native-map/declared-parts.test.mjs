import assert from "node:assert/strict";
import { test } from "node:test";
import { convertElement } from "../../scripts/platforms/convert.mjs";
import { controlTree } from "./controls.mjs";

const location = { file: "main.dart", line: 1, column: 1, start: 0, end: 1 };
const from = { syntax: "inline", text: "chip", location };
const facts = (...list) => list.map(([path, value, more]) => ({ platform: "Flutter", path, value, from, ...more }));
const shown = (type, given, ...list) => {
  const { style = [], unresolvedStyle = [] } = controlTree({ platform: "flutter", type, arguments: given, facts: facts(...list), location }, convertElement);
  return [style.map(({ property }) => property), unresolvedStyle.map(({ reason }) => reason)];
};
const RED = [255, 0, 0, 255];

test("the style of a state counts while the control is in it", () => {
  const color = ["painting.TextStyle.color", RED, { state: "disabled" }];
  assert.deepEqual(shown("material.TextButton", { onPressed: null }, color), [["color"], []]);
  assert.deepEqual(shown("material.TextButton", { onPressed: true }, color), [[], []]);
  assert.deepEqual(shown("material.Switch", { value: true, onChanged: true }, ["painting.TextStyle.color", RED, { state: "selected" }])[0], ["color"]);
});

test("the style of a part of a control is reported while the part shows it", () => {
  assert.deepEqual(shown("material.PopupMenuButton", {}, ["material.PopupMenuButton.color", RED]), [[], ["The background of menu of material.PopupMenuButton has no place in the model"]]);
  const film = (state) => shown("widgets.RawMagnifier", {}, ["painting.TextStyle.color", RED, { on: "film", state }])[1];
  assert.deepEqual(film("pressed"), []);
  assert.deepEqual(film("dragged"), ["The color of film in the state dragged of widgets.RawMagnifier has no place in the model"]);
});

test("the style of a chosen item is reported although the control itself is not chosen", () => {
  const day = (state) => shown("material.DatePickerDialog", {}, ["painting.TextStyle.color", RED, { on: "day", state }])[1];
  assert.deepEqual(day("selected"), ["The color of day in the state selected of material.DatePickerDialog has no place in the model"]);
  assert.deepEqual(day("hovered"), []);
  const label = shown("material.BottomNavigationBar", { items: [] }, ["painting.TextStyle.color", RED, { on: "label", state: "selected" }])[1];
  assert.deepEqual(label, ["The color of label in the state selected of material.BottomNavigationBar has no place in the model"]);
});

test("a container gives its children the size that it declares for them", () => {
  const box = (...children) =>
    controlTree({ platform: "flutter", type: "widgets.FractionallySizedBox", facts: facts(["widgets.FractionallySizedBox.widthFactor", 0.5]), children, location }, convertElement);
  const { children, unresolvedStyle } = box({ type: "widgets.SizedBox" });
  assert.deepEqual([children[0].style.map(({ property, value }) => [property, value.value]), unresolvedStyle], [[["width", 50]], undefined]);
  const rows = controlTree(
    { platform: "flutter", type: "widgets.Table", facts: facts(["painting.BoxDecoration.color", RED, { on: "row-2" }]), children: [{ type: "widgets.TableRow" }, { type: "widgets.TableRow" }], location },
    convertElement,
  );
  assert.deepEqual(rows.children.map(({ style = [] }) => style.map(({ property }) => property)), [[], ["background"]]);
  assert.match(box("A").unresolvedStyle[0].reason, /^The width of child of widgets.FractionallySizedBox has no place/);
});
