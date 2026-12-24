import assert from "node:assert/strict";
import { test } from "node:test";
import { controlTree } from "./controls.mjs";

const location = { file: "a.swift", line: 1, column: 1 };
const tree = (widget) => controlTree({ platform: "ios", location, ...widget }, () => ({}));
const node = (type, given = {}, more = {}) => ({ type, arguments: given, ...more });
const call = (name, given) => ({ name, arguments: given });
const text = (words, ...modifiers) => node("SwiftUICore.Text", { _: words }, { modifiers });
const DELETE = call("onDelete", { perform: "closure" });
const MOVE = call("onMove", { perform: "closure" });

const loop = (rows, ...modifiers) => node("SwiftUICore.ForEach", { content: rows }, { modifiers });
const list = (content, given = {}) => node("SwiftUI.List", { content, ...given });
const nodes = (one) => [one, ...(one.children ?? []).flatMap(nodes)];

/** For each row the numbers and the controls in each of its slots. */
function rows(widget) {
  const found = nodes(tree(widget)).filter(({ control }) => control?.kind === "list-row");
  return found.map((row) => {
    const controls = (ids) => nodes(row).filter(({ id }) => ids.includes(id)).flatMap(nodes).flatMap(({ control }) => (control ? [control.kind, ...(control.state ?? [])] : []));
    const slots = Object.entries(row.control.slots ?? {}).map(([name, ids]) => [name, controls(ids).join(" ")]);
    return [row.control.numbers ?? {}, Object.fromEntries(slots.filter(([, names]) => names))];
  });
}

const DELETES = { editing: 1, delete: 1 };
const MARKED = { choosing: 1 };
const HANDLE = { trailing: "row-handle" };

test("a loop whose rows can be deleted or moved shows how while the list is edited", () => {
  const both = [loop([text("Ada")], DELETE, MOVE)];
  assert.deepEqual(rows(list(both)), [[{}, {}]]);
  for (const editMode of ["active", "transient"]) assert.deepEqual(rows(list(both, { editMode })), [[DELETES, HANDLE]]);
  assert.deepEqual(rows(list(both, { editMode: "inactive" })), [[{}, {}]]);
  assert.deepEqual(rows(list([loop([text("Ada")], MOVE), text("Bob")], { editMode: "active" })), [[{}, HANDLE], [{}, {}]]);
});

test("a row can say that it is not deleted or not moved", () => {
  const off = (name) => text("Ada", call(name, { _: true }));
  assert.deepEqual(rows(list([loop([off("deleteDisabled"), off("moveDisabled")], DELETE, MOVE)], { editMode: "active" })), [[{}, HANDLE], [DELETES, {}]]);
});

test("rows are marked where several can be chosen, and not where one can", () => {
  const content = [text("Ada", call("tag", { _: "a" })), text("Bob", call("tag", { _: "b" }))];
  assert.deepEqual(rows(list(content, { editMode: "active", selection: ["b"] })), [[MARKED, { "leading-accessory": "row-check" }], [MARKED, { "leading-accessory": "row-check selected" }]]);
  assert.deepEqual(rows(list(content, { editMode: "active", selection: "b" })), [[{}, {}], [{}, {}]]);
});

test("a row that is a control already keeps its own parts", () => {
  const link = node("SwiftUI.NavigationLink", { _: "Ada", badge: "3" });
  const [[numbers, slots]] = rows(list([loop([link], DELETE, MOVE)], { editMode: "active", selection: [] }));
  assert.equal(numbers.delete, 1);
  assert.deepEqual([slots["leading-accessory"], slots.trailing], ["row-check", "row-handle"]);
});

test("an edit button names the mode in a page and shows a checkmark in a bar", () => {
  const mode = (editMode) => ({ modifiers: [call("environment", { _: "\\.editMode", value: editMode })] });
  const label = (more) => tree(node("SwiftUI.EditButton", {}, more)).children[0].parts[0].value;
  assert.deepEqual([label(), label(mode("inactive")), label(mode("active"))], ["Edit", "Edit", "Done"]);
  const item = (more) => nodes(tree(node("SwiftUI.NavigationStack", { root: text("Page"), tools: [node("SwiftUI.EditButton")] }, more))).find(({ tag }) => tag === "UIKit.UIBarButtonItem");
  assert.equal(item().children[0].parts[0].value, "Edit");
  const done = item(mode("active"));
  assert.deepEqual([done.control.variant, done.children[0].symbol.name], ["prominent", "checkmark"]);
});
