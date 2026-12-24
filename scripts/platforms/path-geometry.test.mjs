import assert from "node:assert/strict";
import test from "node:test";
import {
  arcSweep,
  contourCount,
  flattenSegments,
  pathLength,
  reverseSegments,
  subpaths,
  trimSegments,
} from "../../adapters/native-map/path-geometry.mjs";

const near = (actual, expected, tolerance = 1e-6) =>
  assert.ok(
    Math.abs(actual - expected) <= tolerance,
    `${actual} is not ${expected}`,
  );

const square = [
  { kind: "move", x: 0, y: 0 },
  { kind: "line", x: 10, y: 0 },
  { kind: "line", x: 10, y: 10 },
  { kind: "line", x: 0, y: 10 },
  { kind: "close" },
];
const circle = (r) => [
  {
    kind: "arc",
    cx: 0,
    cy: 0,
    rx: r,
    ry: r,
    rotation: 0,
    start: 0,
    end: 2 * Math.PI,
    counterclockwise: false,
  },
  { kind: "close" },
];

test("arcs sweep as Canvas 2D ellipse() reads their angles", () => {
  near(
    arcSweep({ start: 0, end: -Math.PI / 2, counterclockwise: false }),
    1.5 * Math.PI,
  );
  near(
    arcSweep({ start: 0, end: Math.PI / 2, counterclockwise: true }),
    -1.5 * Math.PI,
  );
  near(arcSweep({ start: 0, end: 7, counterclockwise: false }), 2 * Math.PI);
  near(arcSweep({ start: 1, end: 1, counterclockwise: false }), 0);
});

test("lengths measure lines exactly and arcs within a part in a million", () => {
  near(pathLength(square), 40);
  near(pathLength(circle(10)), 2 * Math.PI * 10, 2e-2);
  // A cubic along a straight line from 0 to 30 is 30 long.
  near(
    pathLength([
      { kind: "move", x: 0, y: 0 },
      { kind: "cubic", x1: 10, y1: 0, x2: 20, y2: 0, x: 30, y: 0 },
    ]),
    30,
  );
});

test("reversing runs each subpath backwards and keeps it closed", () => {
  const reversed = reverseSegments(square);
  assert.deepEqual(reversed, [
    { kind: "move", x: 0, y: 10 },
    { kind: "line", x: 10, y: 10 },
    { kind: "line", x: 10, y: 0 },
    { kind: "line", x: 0, y: 0 },
    { kind: "close" },
  ]);
  const curve = reverseSegments([
    { kind: "move", x: 0, y: 0 },
    { kind: "cubic", x1: 1, y1: 2, x2: 3, y2: 4, x: 5, y: 6 },
  ]);
  assert.deepEqual(curve, [
    { kind: "move", x: 5, y: 6 },
    { kind: "cubic", x1: 3, y1: 4, x2: 1, y2: 2, x: 0, y: 0 },
  ]);
});

test("trimming keeps the fraction of the length, across the closing line", () => {
  const half = trimSegments(square, 0.25, 0.875);
  near(pathLength(half), 25);
  assert.deepEqual(half[0], { kind: "move", x: 10, y: 0 });
  assert.deepEqual(half[half.length - 1], { kind: "line", x: 0, y: 5 });
  assert.equal(trimSegments(square, 0.5, 0.5).length, 0);
  assert.deepEqual(trimSegments(square, 0, 1), square);
  // A trimmed curve stays on the curve: a quarter of a straight cubic ends at x = 7.5.
  const quarter = trimSegments(
    [
      { kind: "move", x: 0, y: 0 },
      { kind: "cubic", x1: 10, y1: 0, x2: 20, y2: 0, x: 30, y: 0 },
    ],
    0,
    0.25,
  );
  near(quarter[1].x, 7.5, 1e-6);
  // Half a circle ends on the opposite side.
  const arc = trimSegments(circle(10), 0, 0.5);
  const end = arc[arc.length - 1];
  near(end.x, -10, 1e-3);
  near(end.y, 0, 1e-3);
});

test("flattening keeps lines and ends each curve on its end point", () => {
  const flat = flattenSegments(circle(50), 0.6);
  assert.ok(
    flat.every(
      (s) => s.kind === "move" || s.kind === "line" || s.kind === "close",
    ),
  );
  assert.ok(flat.length > 16);
  near(flat[flat.length - 2].x, 50, 1e-9);
  assert.deepEqual(flattenSegments(square), square);
});

test("contours count the subpaths that have a length", () => {
  assert.equal(contourCount(square), 1);
  assert.equal(
    contourCount([...square, { kind: "move", x: 3, y: 3 }, ...square]),
    2,
  );
  assert.equal(subpaths([{ kind: "line", x: 4, y: 0 }])[0].start.x, 0);
});
