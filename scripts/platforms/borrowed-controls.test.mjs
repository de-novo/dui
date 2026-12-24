import assert from "node:assert/strict";
import { test } from "node:test";
import { borrowedControls, knownBorrowed } from "./borrowed-controls.mjs";

test("a look draws no control as another platform does without saying so", () => {
  // One that is gone from the look leaves the list as well: node scripts/platforms/borrowed-controls.mjs --write
  assert.deepEqual(borrowedControls(), knownBorrowed());
});

test("a control that a look has itself or that nothing uses is not borrowed", () => {
  const label = { source: "label", root: { name: "text" } };
  const tables = { cupertino: { look: "cupertino", controls: { "text-label": label, "corner-of-nothing": label } }, uikit: { look: "uikit", extends: "cupertino", controls: {} } };
  assert.deepEqual(borrowedControls(tables), { uikit: ["text-label"] });
  tables.uikit.controls["text-label"] = label;
  assert.deepEqual(borrowedControls(tables), {});
});
