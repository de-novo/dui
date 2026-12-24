import assert from "node:assert/strict";
import test from "node:test";
import { resizedWidths } from "./resized-columns.mjs";

const rule = { frame: "frame", by: "by", style: "style", spacing: "spacing" };
const column = (width, more = {}) => ({ width, column: { arguments: { width, ...more } } });
const widths = (columns, given) => resizedWidths(columns, given, rule);

// What `NSTableView` made of columns of 100, 80 and 138 points, each at least 40 and the last at
// most 160 points wide, in a table of 200, 300 and 400 points.
const MEASURED = {
  noColumnAutoresizing: [[100, 80, 138], [100, 80, 138], [100, 80, 138]],
  uniformColumnAutoresizingStyle: [[55, 40, 93], [90, 70, 128], [124, 104, 160]],
  sequentialColumnAutoresizingStyle: [[100, 48, 40], [100, 80, 108], [100, 128, 160]],
  reverseSequentialColumnAutoresizingStyle: [[40, 40, 108], [70, 80, 138], [170, 80, 138]],
  lastColumnOnlyAutoresizingStyle: [[100, 80, 40], [100, 80, 108], [100, 80, 160]],
  firstColumnOnlyAutoresizingStyle: [[40, 80, 138], [70, 80, 138], [170, 80, 138]],
};

test("columns take the width of their table as AppKit gives it to them", () => {
  const columns = [column(100, { minWidth: 40 }), column(80, { minWidth: 40 }), column(138, { minWidth: 40, maxWidth: 160 })];
  for (const [by, sizes] of Object.entries(MEASURED))
    assert.deepEqual([200, 300, 400].map((width) => widths(columns, { frame: [width, 100], by, style: ".fullWidth", spacing: [0, 0] })), sizes, by);
});

test("each style of a table keeps its own room, and the widths are half points", () => {
  const columns = [column(100), column(100), column(100)];
  const of = (style) => widths(columns, { frame: [500, 100], by: "uniformColumnAutoresizingStyle", style });
  assert.deepEqual([of("inset"), of("fullWidth"), of("plain")], [[144.5, 144.5, 144.5], [151.5, 151.5, 151], [149.5, 149.5, 149.5]]);
});

test("columns keep their widths until the size of the table is known", () => {
  assert.deepEqual(widths([column(100), column(80)], {}), [100, 80]);
  assert.throws(() => widths([column(100)], { frame: "wide" }), /width of the table/);
});
