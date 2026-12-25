import assert from "node:assert/strict";
import { test } from "node:test";
import { borrowedControls, knownBorrowed, newlyUnchecked, splitByProof } from "./borrowed-controls.mjs";

test("a look draws no control as another platform does without saying so", () => {
  // One that is gone from the look leaves the list as well: node scripts/platforms/borrowed-controls.mjs --write
  assert.deepEqual(splitByProof(), knownBorrowed());
});

test("a control that a look has itself or that nothing uses is not borrowed", () => {
  const label = { source: "label", root: { name: "text" } };
  const tables = { cupertino: { look: "cupertino", controls: { "text-label": label, "corner-of-nothing": label } }, uikit: { look: "uikit", extends: "cupertino", controls: {} } };
  assert.deepEqual(borrowedControls(tables), { uikit: ["text-label"] });
  tables.uikit.controls["text-label"] = label;
  assert.deepEqual(borrowedControls(tables), {});
});

test("a borrowed control is proven by the cases that its own host drew of it", () => {
  const cases = () => [
    { id: "switch-on", kind: "switch" },
    { id: "row+badge", kind: "list-row", slots: { trailing: [{ kind: "badge" }] } },
  ];
  const split = splitByProof({ compose: ["badge", "card", "switch"] }, cases);
  assert.deepEqual(split, { compose: { proven: { badge: ["row+badge"], switch: ["switch-on"] }, unchecked: ["card"] } });
  assert.deepEqual(newlyUnchecked(split, { compose: { proven: {}, unchecked: ["card"] } }), []);
  assert.deepEqual(newlyUnchecked(split, { compose: { proven: { card: ["card"] }, unchecked: [] } }), ["compose: card"]);
  assert.deepEqual(newlyUnchecked(split, {}), ["compose: card"]);
});
