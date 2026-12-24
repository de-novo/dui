import assert from "node:assert/strict";
import test from "node:test";
import { controlTree } from "./controls.mjs";

const tree = (type, args) => controlTree({ platform: "android", type, arguments: args, location: { file: "app", line: 1, column: 1 } }, () => ({ style: [], unresolvedStyle: [] }));
const open = (node) => [...(node.unresolvedStyle ?? []).map(({ reason }) => reason), ...(node.children ?? []).flatMap(open)];
const styleOf = (node) => Object.fromEntries((node.style ?? []).map(({ property, value }) => [property, value.value ?? value.kind]));
const textOf = (node, slot) => node.children.find(({ id }) => id === node.control.slots[slot][0]).parts[0].value;
/** The window that the widget shows. */
const windowOf = (node) => node.children.find(({ tag }) => tag === "overlay")?.children[0];

test("a closed preference row says nothing of its dialog", () => {
  const row = tree("android.preference.EditTextPreference", { title: "Name", dialogTitle: "Your name", dialogMessage: "Text" });
  assert.deepEqual(open(row), []);
  assert.equal(windowOf(row), undefined);
});

test("a dialog has the title of its row and the words of the platform where the application gives none", () => {
  const dialog = windowOf(tree("android.preference.EditTextPreference", { title: "Name", isDialogShowing: true }));
  assert.deepEqual([dialog.control.kind, dialog.control.variant], ["alert-dialog", "field"]);
  assert.equal(textOf(dialog, "title"), "Name");
  assert.equal(dialog.control.slots.actions.length, 2);
  assert.ok(dialog.children.some(({ control }) => control?.kind === "text-field"));
});

test("a spinner shows its list over itself, or in a dialog with its prompt", () => {
  const given = { entries: ["Mon", "Tue"], selection: 1, prompt: "Day", isPopupShowing: true };
  const spinner = tree("android.widget.Spinner", given);
  assert.deepEqual(open(spinner), []);
  assert.equal(styleOf(spinner).position, "relative");
  assert.deepEqual([windowOf(spinner).control.kind, windowOf(spinner).control.variant], ["menu", "spinner"]);
  assert.deepEqual(styleOf(spinner.children.find(({ tag }) => tag === "overlay")), { position: "absolute", top: 0, left: 0, minWidth: "lengthExpression" });
  const dialog = windowOf(tree("android.widget.Spinner", { ...given, spinnerMode: "dialog" }));
  assert.deepEqual([dialog.control.kind, textOf(dialog, "title")], ["alert-dialog", "Day"]);
});

test("a list of choices marks the value of the row", () => {
  const dialog = windowOf(tree("android.preference.ListPreference", { title: "Size", entries: ["Small", "Large"], entryValues: ["s", "l"], defaultValue: "l", isDialogShowing: true }));
  const rows = dialog.children.filter(({ control }) => control?.kind === "list-row");
  assert.deepEqual(rows.map(({ control }) => control.state ?? []), [[], ["checked"]]);
});
