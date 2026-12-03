import assert from "node:assert/strict";
import { test } from "node:test";
import { analyzeGeometry, type GeometryInput, type Rect } from "./geometry-root-causes.mts";

function rect(x: number, y: number, width = 100, height = 20): Rect {
  return { x, y, width, height };
}

function entry(
  key: string,
  actual: Rect,
  expected: Rect,
  relations: Partial<GeometryInput> = {},
): GeometryInput {
  return { key, actual, expected, ...relations };
}

function classifications(inputs: GeometryInput[]): Map<string, string> {
  return new Map(analyzeGeometry(inputs, 4).map((row) => [row.key, row.classification]));
}

test("a single root shift marks descendants as inherited drift", () => {
  const rootExpected = rect(0, 0, 100, 100);
  const rootActual = rect(20, 24, 100, 100);
  const childExpected = rect(10, 10, 80, 20);
  const childActual = rect(30, 34, 80, 20);
  const grandchildExpected = rect(15, 15, 30, 10);
  const grandchildActual = rect(35, 39, 30, 10);
  const result = classifications([
    entry("root", rootActual, rootExpected),
    entry("child", childActual, childExpected, {
      parentKey: "root",
      actualParent: rootActual,
      expectedParent: rootExpected,
    }),
    entry("grandchild", grandchildActual, grandchildExpected, {
      parentKey: "child",
      actualParent: childActual,
      expectedParent: childExpected,
    }),
  ]);
  assert.equal(result.get("root"), "root-cause");
  assert.equal(result.get("child"), "inherited-drift");
  assert.equal(result.get("grandchild"), "inherited-drift");
});

test("independent roots in separate stable parents are both root causes", () => {
  const parent = rect(0, 0, 300, 200);
  const leftExpected = rect(0, 0, 100, 20);
  const leftActual = rect(0, 0, 112, 20);
  const rightExpected = rect(150, 40, 100, 20);
  const rightActual = rect(150, 49, 100, 20);
  const result = classifications([
    entry("parent", parent, parent),
    entry("left", leftActual, leftExpected, {
      parentKey: "parent",
      actualParent: parent,
      expectedParent: parent,
    }),
    entry("right", rightActual, rightExpected, {
      parentKey: "parent",
      actualParent: parent,
      expectedParent: parent,
    }),
  ]);
  assert.equal(result.get("left"), "root-cause");
  assert.equal(result.get("right"), "root-cause");
});

test("a resize-only root is a root cause and the displaced sibling is inherited drift", () => {
  const parent = rect(0, 0, 200, 200);
  const rootExpected = rect(0, 0, 200, 50);
  const rootActual = rect(0, 0, 200, 74);
  const child = rect(10, 10, 100, 20);
  const siblingExpected = rect(0, 50, 200, 20);
  const siblingActual = rect(0, 74, 200, 20);
  const inputs = [
    entry("parent", parent, parent),
    entry("root", rootActual, rootExpected, {
      parentKey: "parent",
      actualParent: parent,
      expectedParent: parent,
    }),
    entry("child", child, child, {
      parentKey: "root",
      actualParent: rootActual,
      expectedParent: rootExpected,
    }),
    entry("sibling", siblingActual, siblingExpected, {
      parentKey: "parent",
      previousSiblingKey: "root",
      actualParent: parent,
      expectedParent: parent,
      actualPreviousSibling: rootActual,
      expectedPreviousSibling: rootExpected,
    }),
  ];
  const analyses = analyzeGeometry(inputs, 4);
  const result = new Map(analyses.map((row) => [row.key, row.classification]));
  const sibling = analyses.find((row) => row.key === "sibling");
  assert.equal(result.get("root"), "root-cause");
  assert.equal(result.get("child"), "within-threshold");
  assert.equal(result.get("sibling"), "inherited-drift");
  assert.equal(sibling?.relativeToParent?.deltas.y, 24);
  assert.equal(sibling?.previousSiblingOffset?.deltas.y, 24);
  assert.equal(sibling?.previousSiblingOffset?.deltas.yFromBottom, 0);
  assert.equal(sibling?.localMaxAbsDelta, 0);
});

test("an element with an unpaired parent is not reported as a root cause", () => {
  const result = classifications([
    entry("orphan", rect(10, 20, 120, 20), rect(10, 20, 100, 20), {
      parentKey: "missing-parent",
      actualParent: rect(0, 0, 200, 200),
      expectedParent: rect(0, 0, 200, 200),
    }),
  ]);
  assert.equal(result.get("orphan"), "unclassified");
});

test("an independent parent frame can expose a nested candidate", () => {
  const parentExpected = rect(100, 0, 13, 13);
  const parentActual = rect(89, 0, 24, 13);
  const childExpected = rect(103.25, 4.875, 6.5, 3.25);
  const childActual = rect(97.75, 4.875, 6.5, 3.25);
  const result = classifications([
    entry("parent", parentActual, parentExpected),
    entry("child", childActual, childExpected, {
      parentKey: "parent",
      actualParent: parentActual,
      expectedParent: parentExpected,
      independentParentFrame: true,
    }),
  ]);
  assert.equal(result.get("parent"), "root-cause");
  assert.equal(result.get("child"), "root-cause");
});
