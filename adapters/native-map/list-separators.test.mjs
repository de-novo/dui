import assert from "node:assert/strict";
import test from "node:test";
import { convertWidget } from "../../scripts/platforms/input-proofs.mjs";
import { cellLines } from "./list-separators.mjs";

const cell = (text) => ({ type: "UIKit.UICollectionViewListCell", arguments: { text } });
const list = (appearance, separators) => {
  const using = { type: "UIKit.UICollectionLayoutListConfiguration", arguments: { appearance, ...(separators ? { separatorConfiguration: { type: "UIKit.UIListSeparatorConfiguration", arguments: separators } } : {}) } };
  const collectionViewLayout = { type: "UIKit.UICollectionViewCompositionalLayout.list", arguments: { using } };
  return convertWidget("ios", { type: "UIKit.UICollectionView", arguments: { collectionViewLayout, subviews: ["A", "B"].map(cell) } });
};
const numbers = (...given) => list(...given).content.map((row) => row.control.numbers);

test("the cells of a list layout have the lines of their place", () => {
  assert.deepEqual(numbers("plain"), [
    { line: 1, cell: 1 },
    { line: 1, cell: 1 },
  ]);
  assert.deepEqual(numbers("insetGrouped"), [
    { first: 1, untitled: 1, line: 1, cell: 1 },
    { last: 1, cell: 1 },
  ]);
});

test("a layout hides the line under every cell or shows one over it", () => {
  assert.deepEqual(numbers("grouped", { bottomSeparatorVisibility: "hidden" }), [
    { first: 1, untitled: 1, cell: 1, "no-line-below": 1 },
    { last: 1, cell: 1, "no-line-below": 1 },
  ]);
  assert.deepEqual(numbers("plain", { topSeparatorVisibility: "UIKit.UIListSeparatorConfiguration.Visibility.visible" })[1], { line: 1, cell: 1, "line-above": 1 });
});

test("separators that say something unknown are reported", () => {
  assert.equal(cellLines({ arguments: { visualEffect: "blur" } }), undefined);
  assert.equal(cellLines({ arguments: { topSeparatorVisibility: "maybe" } }), undefined);
  assert.match(JSON.stringify(list("plain", { visualEffect: "blur" }).open), /separatorConfiguration/);
});
