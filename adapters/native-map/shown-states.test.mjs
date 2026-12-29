import assert from "node:assert/strict";
import test from "node:test";
import { prepare } from "./widgets.mts";

const names = (given) => Object.keys(prepare({ platform: "macos", type: "AppKit.NSButton", arguments: given }).arguments);

test("shows the other title when exactly one of the two sets has the contents in it", () => {
  const toggle = { alternateTitle: "On", buttonType: "toggle" };
  assert.deepEqual(names(toggle), ["buttonType"]);
  assert.deepEqual(names({ ...toggle, state: "on" }), ["alternateTitle", "buttonType"]);
  assert.deepEqual(names({ ...toggle, isHighlighted: true }), ["alternateTitle", "buttonType", "isHighlighted"]);
  assert.deepEqual(names({ ...toggle, state: "on", isHighlighted: true }), ["buttonType", "isHighlighted"]);
  assert.deepEqual(names({ alternateTitle: "On", buttonType: "pushOnPushOff", state: "on" }), ["buttonType", "state"]);
});

test("leaves out a state that the button does not show", () => {
  assert.deepEqual(names({ isHighlighted: true, highlightsBy: [] }), ["highlightsBy"]);
  assert.deepEqual(names({ isHighlighted: true, highlightsBy: "pushInCellMask" }), ["isHighlighted", "highlightsBy"]);
  assert.deepEqual(names({ checkboxWithTitle: "A", state: "on" }), ["checkboxWithTitle", "state"]);
  assert.deepEqual(names({ bezelStyle: "disclosure", state: "on" }), ["bezelStyle", "state"]);
});
