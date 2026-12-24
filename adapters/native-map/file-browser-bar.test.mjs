import assert from "node:assert/strict";
import test from "node:test";
import { convertWidget } from "../../scripts/platforms/input-proofs.mjs";

const item = (title, more = {}) => ({ type: "UIKit.UIBarButtonItem", arguments: { title, ...more } });

test("a button at the end of the screen of files stands on the glass that is there, one at the start on its own", () => {
  const { slots } = convertWidget("ios", {
    type: "UIKit.UIDocumentBrowserViewController",
    arguments: { additionalLeadingNavigationBarButtonItems: [item("First")], additionalTrailingNavigationBarButtonItems: [item("Last", { isEnabled: false })] },
  });
  assert.equal(slots.leading[0].control.variant, undefined);
  assert.equal(slots.trailing[0].control.variant, "shared");
  assert.deepEqual(slots.trailing[0].control.state, ["disabled"]);
});
