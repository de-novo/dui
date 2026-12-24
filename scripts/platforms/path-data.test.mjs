import assert from "node:assert/strict";
import test from "node:test";
import { parsePathData, pathDataSegments } from "../../adapters/native-map/path-data.mjs";

const close = (a, b) => assert(Math.abs(a - b) < 1e-9, `${a} is not ${b}`);

test("path strings read as SVG 2 path data, with repeated and packed numbers", () => {
  assert.deepEqual(parsePathData("M1-2.5.5 0l3 4 5 6"), [
    { op: "moveTo", x: 1, y: -2.5 },
    { op: "lineTo", x: 0.5, y: 0 },
    { op: "relativeLineTo", x: 3, y: 4 },
    { op: "relativeLineTo", x: 5, y: 6 },
  ]);
  // Arc flags may be written without separators (SVG 2 §9.3.9).
  assert.deepEqual(parsePathData("M0 0a5 5 0 1020 0").at(-1), {
    op: "relativeArcTo",
    rx: 5,
    ry: 5,
    rotation: 0,
    largeArc: true,
    sweep: false,
    x: 20,
    y: 0,
  });
  // An error keeps what came before it.
  assert.equal(parsePathData("M0 0L5 5 X 1").length, 2);
  assert.equal(typeof parsePathData("5 5"), "string");
});

test("lines along an axis and reflected curves take the current point", () => {
  const segments = pathDataSegments(
    "M10 10h5v5H0V0 C1 1 2 2 3 3S5 5 6 6Q7 7 8 8T10 10",
  );
  assert.deepEqual(segments.slice(0, 5), [
    { kind: "move", x: 10, y: 10 },
    { kind: "line", x: 15, y: 10 },
    { kind: "line", x: 15, y: 15 },
    { kind: "line", x: 0, y: 15 },
    { kind: "line", x: 0, y: 0 },
  ]);
  // The first control point of S reflects the last one of C about the current point.
  assert.deepEqual(segments[6], {
    kind: "cubic",
    x1: 4,
    y1: 4,
    x2: 5,
    y2: 5,
    x: 6,
    y: 6,
  });
  assert.deepEqual(segments[8], { kind: "quad", x1: 9, y1: 9, x: 10, y: 10 });
  // Without a curve before it, the control point is the current point.
  assert.deepEqual(pathDataSegments("M1 2T3 4")[1], {
    kind: "quad",
    x1: 1,
    y1: 2,
    x: 3,
    y: 4,
  });
});

test("an arc to an end point becomes the arc around its center", () => {
  const [, arc] = pathDataSegments("M0 0A10 10 0 0 1 20 0");
  close(arc.cx, 10);
  close(arc.cy, 0);
  close(arc.start, Math.PI);
  close(arc.end, 2 * Math.PI);
  assert.equal(arc.counterclockwise, false);
  // Radii too small for the end points grow until they reach (SVG 2 B.2.5).
  const [, grown] = pathDataSegments("M0 0A1 1 0 0 0 20 0");
  close(grown.rx, 10);
  assert.equal(grown.counterclockwise, true);
  // A zero radius draws a line; an arc to its own start draws nothing.
  assert.deepEqual(pathDataSegments("M0 0A0 5 0 0 1 4 0")[1], {
    kind: "line",
    x: 4,
    y: 0,
  });
  assert.equal(pathDataSegments("M0 0A5 5 0 0 1 0 0").length, 1);
  // Rotation is in degrees and becomes radians.
  close(pathDataSegments("M0 0A10 5 90 0 1 0 20")[1].rotation, Math.PI / 2);
});

test("a node that is missing a field is not path data", () => {
  assert.equal(typeof pathDataSegments([{ op: "lineTo", x: 1 }]), "string");
  assert.equal(
    typeof pathDataSegments([{ op: "spiralTo", x: 1, y: 1 }]),
    "string",
  );
});
