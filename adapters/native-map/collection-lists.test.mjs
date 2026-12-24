import assert from "node:assert/strict";
import { test } from "node:test";
import { asTable } from "./collection-lists.mjs";

const rule = { by: "collectionViewLayout", layout: "Layout.list", using: "using", as: "UIKit.UITableView" };
const view = (layout) => ({ type: "UIKit.UICollectionView", arguments: { collectionViewLayout: layout, subviews: ["Tea"] } });
const list = (facts, more) => ({ type: "Layout.list", arguments: { using: { type: "Configuration", arguments: facts }, ...more } });

test("a collection with the layout of a list is a table in the style of its appearance", () => {
  assert.deepEqual(asTable(view(list({ appearance: "insetGrouped", headerTopPadding: 4 })), rule), {
    type: "UIKit.UITableView",
    cells: { numbers: { cell: 1 }, isLined: true },
    arguments: { subviews: ["Tea"], headerTopPadding: 4, style: "insetGrouped" },
  });
});

test("any other layout leaves the collection as it is", () => {
  for (const layout of [{ type: "Layout.grid" }, undefined, list({}), list({ appearance: "plain" }, { environment: "wide" })]) assert.deepEqual(asTable(view(layout), rule), view(layout));
  assert.deepEqual(asTable(view(list({ appearance: "plain" })), undefined), view(list({ appearance: "plain" })));
});
