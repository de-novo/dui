// The lists that a field and a combo box of GTK open, and a window that fills the screen.
import assert from "node:assert/strict";
import test from "node:test";
import { controlTree } from "./controls.mjs";

const location = { file: "app", line: 1, column: 1 };
const tree = (type, args) => controlTree({ platform: "gtk", type, arguments: args, location }, () => ({ style: [], unresolvedStyle: [] }));
const openIn = (node) => [...(node.unresolvedStyle ?? []).map(({ reason }) => reason), ...(node.children ?? []).flatMap(openIn)];
const listOf = (node) => node.children.find(({ tag }) => tag === "overlay")?.children[0];
const textIn = (node) => (node.parts ? node.parts[0].value : node.children.map(textIn).join());
const rowsOf = (node) => listOf(node).children.map((row) => [textIn(row), ...(row.control.state ?? [])]);
const store = (...rows) => ({ type: "GtkListStore", arguments: { rows: rows.map((values) => ({ values })) } });

const NAMES = store(["Alpha"], ["Beta"], ["Alps"], ["Metal"]);
const entry = (text, completion) => tree("GtkEntry", { text, completion: { type: "GtkEntryCompletion", arguments: { model: NAMES, "text-column": 0, ...completion } } });

test("the list below an entry has the rows that begin with its text", () => {
  const shown = entry("al", { isPopupShowing: true });
  assert.deepEqual(rowsOf(shown), [["Alpha"], ["Alps"]]);
  assert.deepEqual([listOf(shown).control.kind, listOf(shown).control.variant], ["menu", "completion"]);
  assert.deepEqual(openIn(shown), []);
});

test("a completion that is not open says nothing", () => {
  const closed = entry("al", { "popup-single-match": false });
  assert.equal(listOf(closed), undefined);
  assert.deepEqual(openIn(closed), []);
});

test("a function of the app decides which rows match, once its result is known", () => {
  const chosen = entry("al", { isPopupShowing: true, "match-func": { result: [false, true, false, true] } });
  assert.deepEqual(rowsOf(chosen), [["Beta"], ["Metal"]]);
  assert.match(openIn(entry("al", { isPopupShowing: true, "match-func": "matches" }))[0], /match-func/);
  assert.match(openIn(entry("zz", { isPopupShowing: true }))[0], /No row/);
});

test("the list of a combo box marks the active row", () => {
  const given = { model: store(["t", "Tea"], ["m", "Milk"]), "id-column": 0, "active-id": "m", cells: [{ type: "GtkCellRendererText", attributes: { text: 1 } }] };
  assert.deepEqual(rowsOf(tree("GtkComboBox", { ...given, "popup-shown": true })), [["Tea"], ["Milk", "hovered"]]);
  assert.equal(listOf(tree("GtkComboBox", { ...given, "popup-shown": false })), undefined);
});

test("a window that fills the screen says so to the buttons in its bar", () => {
  const numbers = (given) => {
    const window = tree("GtkWindow", { titlebar: { type: "GtkHeaderBar", arguments: { "decoration-layout": ":maximize,close" } }, ...given });
    const buttons = window.children[0].children.at(-1);
    return [window.control.numbers, buttons.control.numbers];
  };
  assert.deepEqual(numbers({ maximized: true }), [{ maximized: 1 }, { "without-minimize": 1, maximized: 1 }]);
  assert.deepEqual(numbers({}), [undefined, { "without-minimize": 1 }]);
  assert.deepEqual(numbers({ fullscreened: true })[0], { fullscreen: 1 });
});
