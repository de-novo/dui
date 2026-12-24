// The options of GTK controls that decide what they draw: the columns and the gestures of a window
// of shortcuts, a combo box with an entry, and the handle between two panes.
import assert from "node:assert/strict";
import test from "node:test";
import { controlTree } from "./controls.mjs";

const location = { file: "app", line: 1, column: 1 };
const tree = (type, args) => controlTree({ platform: "gtk", type, arguments: args, location }, () => ({ style: [], unresolvedStyle: [] }));
const open = (node) => (node.unresolvedStyle ?? []).map(({ reason }) => reason);

const key = (name) => ({ type: "GtkShortcutsShortcut", arguments: { title: `Key ${name}`, accelerator: `<Control>${name}` } });
const group = (title, keys = "abc") => ({ type: "GtkShortcutsGroup", arguments: { title, children: [...keys].map(key) } });
const titleOf = ({ control, children }) => children.find(({ id }) => control.slots.title.includes(id)).parts[0].value;
const columnsOf = (section) => section.children.map(({ children }) => children.map(titleOf));

// What GTK 4.24 drew in the reference host: a group counts one line for its title.
test("the groups of a section fill columns of at most so many lines", () => {
  const groups = ["1", "2", "3", "4", "5", "6"].map((name) => group(name));
  const section = tree("GtkShortcutsSection", { "max-height": 12, children: groups });
  assert.deepEqual(columnsOf(section), [["1", "2", "3"], ["4", "5", "6"]]);
  assert.deepEqual(open(section), []);
  assert.deepEqual(columnsOf(tree("GtkShortcutsSection", { children: groups.slice(0, 4) })), [["1", "2", "3"], ["4"]]);
});

test("groups that need more than a page stay open", () => {
  const section = tree("GtkShortcutsSection", { "max-height": 6, children: ["1", "2", "3"].map((name) => group(name)) });
  assert.deepEqual(columnsOf(section), [["1"], ["2"]]);
  assert.match(open(section)[0], /children/);
  assert.match(open(tree("GtkShortcutsSection", { children: "groups()" }))[0], /children/);
});

test("a gesture shows its text, and an unknown one stays open", () => {
  const row = (args) => tree("GtkShortcutsShortcut", { title: "Zoom", ...args });
  const subtitle = (node) => node.children.find(({ id }) => node.control.slots.subtitle?.includes(id))?.parts[0].value;
  assert.equal(subtitle(row({ "shortcut-type": "GTK_SHORTCUT_GESTURE_PINCH" })), "Two finger pinch");
  assert.equal(row({ "shortcut-type": "GTK_SHORTCUT_GESTURE_ROTATE_CLOCKWISE" }).control.variant, "rotate-clockwise");
  assert.equal(subtitle(row({ "shortcut-type": "GTK_SHORTCUT_GESTURE", subtitle: "Own" })), "Own");
  assert.equal(row({ "shortcut-type": "GTK_SHORTCUT_ACCELERATOR", accelerator: "a" }).control.numbers, undefined);
  assert.match(open(row({ "shortcut-type": "GTK_SHORTCUT_GESTURE_ROTATE_COUNTERCLOCKWISE" }))[0], /shortcut-type/);
});

test("the keys with more than a letter are named", () => {
  assert.deepEqual(tree("GtkShortcutLabel", { accelerator: "<Control><Shift>a" }).control.numbers, { word: 0, "word-2": 1 });
  assert.equal(tree("GtkShortcutLabel", { accelerator: "a" }).control.numbers, undefined);
});

test("a cell runs its lines together only when the app asks for one paragraph", () => {
  const text = (args) => tree("GtkCellRendererText", { text: "One\r\nTwo\nThree", ...args }).children[0].parts[0].value;
  assert.equal(text({ "single-paragraph-mode": true }), "One\u21b5Two\u21b5Three");
  assert.equal(text({ "single-paragraph-mode": false }), "One\r\nTwo\nThree");
});

test("a combo box is an entry only with an entry, and in a cell only while it is edited", () => {
  const numbers = (type, args) => tree(type, args).control.numbers;
  assert.deepEqual(numbers("GtkComboBoxText", {}), { cell: 1 });
  assert.deepEqual(numbers("GtkComboBoxText", { "has-entry": true }), { entry: 1 });
  assert.equal(numbers("GtkCellRendererCombo", { text: "Tea" }), undefined);
  assert.deepEqual(numbers("GtkCellRendererCombo", { text: "Tea", editing: true }), { editor: 1, entry: 1 });
  assert.deepEqual(numbers("GtkCellRendererCombo", { text: "Tea", editing: true, "has-entry": false }), { editor: 1, cell: 1 });
  assert.deepEqual(tree("GtkCellRendererCombo", { text: "Tea", editing: true }).control.state, ["focused"]);
});

test("the handle between two panes follows the orientation", () => {
  const label = (text) => ({ type: "GtkLabel", arguments: { label: text } });
  const handle = (args) => tree("GtkPaned", { "start-child": label("A"), "end-child": label("B"), ...args }).children[1].control;
  assert.deepEqual([handle({}).variant, handle({}).numbers], ["vertical", undefined]);
  assert.deepEqual([handle({ orientation: "vertical", "wide-handle": true }).variant, handle({ orientation: "vertical", "wide-handle": true }).numbers], [undefined, { wide: 1 }]);
});
