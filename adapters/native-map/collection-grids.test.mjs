// The places that AppKit's layout objects gave the items of a collection view, as measured.
import assert from "node:assert/strict";
import { test } from "node:test";
import { readContent } from "./content-facts.mjs";

const item = (more = {}) => ({ type: "AppKit.NSView", arguments: { ...more } });
const view = (layout, items, more = {}) =>
  readContent({ platform: "macos", type: "AppKit.NSCollectionView", arguments: { subviews: items, collectionViewLayout: { type: `AppKit.${layout[0]}`, arguments: layout[1] }, ...more } });
const styleOf = (found) => Object.fromEntries(found.style);
const tracks = (found, property = "gridTemplateColumns") => styleOf(found)[property].tracks;
const items = (count) => Array.from({ length: count }, () => item());

test("a grid layout has no more columns than items, and rows for all of them", () => {
  const three = ["NSCollectionViewGridLayout", { maximumNumberOfColumns: 3 }];
  assert.equal(tracks(view(three, items(5))).length, 3);
  assert.equal(tracks(view(three, items(5)), "gridTemplateRows").length, 2);
  assert.equal(tracks(view(three, items(2))).length, 2);
  assert.equal(tracks(view(["NSCollectionViewGridLayout", {}], items(4))).length, 4);
});

test("the largest size of an item ends the share of the room", () => {
  const found = view(["NSCollectionViewGridLayout", { maximumNumberOfColumns: 2, minimumItemSize: [60, 40], maximumItemSize: [80, 50] }], items(2));
  assert.deepEqual(tracks(found)[0], { min: { value: 60, unit: "px" }, max: { value: 80, unit: "px" } });
});

test("a least size without a number of columns stays open: the view decides how many fit", () => {
  assert.deepEqual(view(["NSCollectionViewGridLayout", { minimumItemSize: [60, 40] }], items(4)).unresolved, ["collectionViewLayout"]);
});

test("a flow layout has as many columns as fit, and one alone stands in the middle", () => {
  const flow = (more) => view(["NSCollectionViewFlowLayout", { itemSize: [50, 20], ...more }], items(8), { frame: { width: 300, height: 200 } });
  assert.equal(tracks(flow({})).length, 5);
  assert.equal(tracks(flow({ minimumInteritemSpacing: 60 })).length, 3);
  assert.equal(styleOf(flow({})).justifyContent, "spaceBetween");
  assert.equal(styleOf(flow({ itemSize: [200, 20] })).justifyContent, "center");
});

test("items that say their frame need no lines, and a view behind them is no item", () => {
  const three = ["NSCollectionViewGridLayout", { maximumNumberOfColumns: 3 }];
  assert.deepEqual(view(three, [item({ frame: [0, 0, 10, 10] })]).style, []);
  const found = view(three, items(3), { backgroundView: item() });
  assert.equal(found.children[1].children[0].type, "items");
});

test("a flow layout of an iPhone spreads its items as UIKit does, down and across", () => {
  const phone = (more, frame = { width: 300, height: 130 }) =>
    readContent({ platform: "ios", type: "UIKit.UICollectionView", arguments: { subviews: items(7), collectionViewLayout: { type: "UIKit.UICollectionViewFlowLayout", arguments: more }, frame } });
  // Measured: squares of 50 points without a size, four of 60 points, three with 24 points between.
  assert.equal(tracks(phone({})).length, 5);
  assert.equal(tracks(phone({ itemSize: [60, 40] })).length, 4);
  assert.equal(tracks(phone({ itemSize: [60, 40], minimumInteritemSpacing: 24 })).length, 3);
  // Measured: two rows at the edges of 130 points, and one row in the middle of 60.
  const across = (height) => styleOf(phone({ itemSize: [60, 40], scrollDirection: "horizontal" }, { width: 300, height }));
  assert.equal(across(130).gridTemplateRows.tracks.length, 2);
  assert.equal(across(130).alignContent, "spaceBetween");
  assert.equal(across(60).alignContent, "center");
  // Items that say their own size share no columns.
  assert.equal(styleOf(phone({ estimatedItemSize: [70, 30] })).gridTemplateColumns, undefined);
});
