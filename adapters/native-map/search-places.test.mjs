import assert from "node:assert/strict";
import { test } from "node:test";
import { searchApart } from "./search-places.mjs";

const field = (placement) => ({ type: "UIKit.UISearchBar", arguments: { text: "", ...(placement ? { placement } : {}) } });

test("a search field in the middle of the bar leaves the usual place", () => {
  assert.deepEqual(searchApart(["Page", field(".toolbarPrincipal")]), { center: [field()], others: ["Page"] });
});

test("the usual places need no word on the field, and an unknown one stays on it", () => {
  assert.deepEqual(searchApart([field("automatic")]).others, [field()]);
  assert.deepEqual(searchApart([field({ type: "SwiftUI.SearchFieldPlacement.navigationBarDrawer", arguments: { displayMode: "always" } })]).others, [field()]);
  assert.deepEqual(searchApart([field("toolbar")], ["toolbar"]).others, [field()]);
  assert.deepEqual(searchApart([field("sidebar")]).others, [field("sidebar")]);
});
