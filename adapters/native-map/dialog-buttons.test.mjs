import assert from "node:assert/strict";
import test from "node:test";
import { contentRules } from "./content-rules.mjs";
import { dialogSlots } from "./dialog-buttons.mjs";

const isButton = ({ type }) => type.endsWith("Button");
const button = (label, more = {}) => ({ type: "SwiftUI.Button", arguments: { _: label, ...more } });
/** The buttons that a dialog of this class shows, `*` after the one that Return presses. */
function shown(type, actions) {
  const { $dialog } = contentRules("macos", type).exact;
  const { actions: buttons } = dialogSlots({ actions }, $dialog, isButton);
  const marks = { default: "*", destructive: "!" };
  return buttons.map(({ arguments: { _, title, dialogRole, controlSize } }) => {
    assert.equal(controlSize, "large");
    return `${_ ?? title}${marks[dialogRole] ?? ""}`;
  });
}

// What SwiftUI put into the panels that the AppKit reference host took from it.
test("SwiftUI picks the default button of an alert and adds the way out", () => {
  const [cancel, destroy] = [button("C", { role: "cancel" }), button("D", { role: "destructive" })];
  const alert = (...actions) => shown("SwiftUI.Alert", actions);
  assert.deepEqual(alert(), ["OK*"]);
  assert.deepEqual(alert(button("A"), button("B")), ["A*", "B"]);
  assert.deepEqual(alert(button("A"), destroy), ["A*", "D!", "Cancel"]);
  assert.deepEqual(alert(destroy, button("B")), ["D!", "B", "Cancel"]);
  assert.deepEqual(alert(cancel, button("B")), ["B*", "C"]);
  assert.deepEqual(alert(cancel), ["C"]);
  assert.deepEqual(alert(destroy, cancel, button("B")), ["D!", "B", "C"]);
  assert.deepEqual(alert(button("A"), button("B", { keyboardShortcut: "KeyboardShortcut.defaultAction" })), ["A", "B*"]);
});

test("A confirmation dialog of SwiftUI always has a way out", () => {
  const dialog = (...actions) => shown("SwiftUI.ActionSheet", actions);
  assert.deepEqual(dialog(button("A"), button("B")), ["A*", "B", "Cancel"]);
  assert.deepEqual(dialog(button("A"), button("No", { role: "cancel" })), ["A*", "No"]);
  assert.deepEqual(dialog(), ["OK*"]);
});

test("AppKit knows the way out of an alert by its title", () => {
  const alert = (...titles) => shown("AppKit.NSAlert", titles);
  assert.deepEqual(alert("A", "Cancel", "B"), ["A*", "B", "Cancel"]);
  assert.deepEqual(alert("Cancel", "A", "B"), ["A", "B", "Cancel"]);
  assert.deepEqual(alert(), ["OK*"]);
});

test("A text field among the actions stands above the buttons", () => {
  const { $dialog } = contentRules("macos", "SwiftUI.Alert").exact;
  const field = { type: "SwiftUI.TextField", arguments: {} };
  const { actions, content } = dialogSlots({ actions: [field, button("A")] }, $dialog, isButton);
  assert.deepEqual([content, actions.length], [[field], 1]);
});

test("A page that draws the buttons itself takes only what they say", () => {
  const { $dialog } = contentRules("ios", "SwiftUI.DocumentLaunchView").exact;
  const picture = { type: "SwiftUI.Label", arguments: { _: "New" } };
  const { actions } = dialogSlots({ actions: [button("Open"), { type: "SwiftUI.Button", arguments: { label: [picture] } }] }, $dialog, isButton);
  assert.deepEqual(actions, ["Open", picture]);
  assert.deepEqual(dialogSlots({ title: ["Notes"] }, $dialog, isButton), { title: ["Notes"] });
});

test("The launch screen of documents keeps one button beside a menu, and names those without words", () => {
  const actions = (type, ...items) => {
    const { $dialog } = contentRules("ios", `SwiftUI.${type}`).exact;
    return dialogSlots({ actions: items }, $dialog, isButton).actions;
  };
  const create = { type: "SwiftUI.NewDocumentButton", arguments: {} };
  // Measured on an iPhone with iOS 26.5.
  assert.deepEqual(actions("DocumentGroupLaunchScene", create, button("Delete"), button("Off")), ["Create Document", "More..."]);
  assert.deepEqual(actions("DocumentLaunchView", button("Open"), button("Off")), ["Open", "Off"]);
  assert.deepEqual(actions("DocumentGroupLaunchScene"), ["Create Document"]);
  assert.equal(actions("DocumentLaunchView"), undefined);
});
