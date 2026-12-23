import assert from "node:assert/strict";
import test from "node:test";
import measured from "../../rules/controls/measured/compose-drawing.v1.json" with { type: "json" };
import { composeMesh, swiftMesh } from "../../adapters/native-map/mesh-fill.mjs";
import { convertElement } from "./convert.mjs";

const RED = [255, 0, 0, 255];
const BLUE = [0, 0, 255, 255];
const place = (x, y) => ({ x, y });
const vertex = (row, column, x, y, color, more) => ({
  row,
  column,
  position: place(x, y),
  color,
  ...more,
});

test("a Compose mesh keeps its handles and makes up the ones it lacks", () => {
  const { paint } = composeMesh({
    rows: 1,
    columns: 2,
    hasBicubicColor: true,
    vertices: [
      vertex(0, 0, 0, 0, RED, { rightControlPoint: place(0.1, 0.2) }),
      vertex(0, 1, 0.5, 0.3, BLUE),
      vertex(0, 2, 1, 0, RED),
      vertex(1, 0, 0, 1, BLUE),
      vertex(1, 1, 0.5, 1, RED),
    ],
  });
  assert.deepEqual([paint.columns, paint.rows, paint.curve], [2, 1, "smooth"]);
  assert.deepEqual(paint.interpolation, { space: "oklab" });
  const [first, middle] = paint.points;
  assert.deepEqual(first.right, place(0.1, 0.2));
  assert.equal(first.left, undefined);
  assert.equal(first.top, undefined);
  // In the middle the handles follow the line between the neighbors, which is level here.
  const reach = 0.33 * Math.hypot(0.5, 0.3);
  assert.deepEqual(middle.right, place(Number(reach.toFixed(6)), 0));
  assert.deepEqual(middle.left, place(-Number(reach.toFixed(6)), 0));
  // A vertex that is not set is clear and lies at the origin.
  assert.deepEqual([paint.points[5].x, paint.points[5].color], [0, "#00000000"]);
});

test("the recorded layers of the Compose meshes are current", () => {
  const { meshes } = measured.measured;
  assert.equal(Object.keys(meshes).length, 14);
  for (const [name, { given, paint }] of Object.entries(meshes))
    assert.deepEqual(composeMesh(given).paint, paint, name);
});

test("a mesh with a vertex outside of its grid or without a color is not converted", () => {
  const mesh = (vertices) => composeMesh({ rows: 1, columns: 1, vertices });
  assert.equal(mesh([vertex(2, 0, 0, 0, RED)]), undefined);
  assert.equal(mesh([vertex(0, 0, 0, 0, "red")]), undefined);
  assert.equal(composeMesh({ rows: 0, columns: 1, vertices: [] }), undefined);
});

test("a mesh painter fills its box at any scale", () => {
  const vertices = [vertex(0, 0, 0, 0, RED), vertex(0, 1, 1, 0, BLUE)];
  const { style, unresolvedStyle } = convertElement(
    [
      {
        platform: "Compose",
        path: "androidx.compose.ui.draw.PainterModifierKt.paint",
        value: { painter: { value: { rows: 1, columns: 1, vertices } } },
        from: {
          syntax: "modifier",
          text: "paint",
          location: { file: "a", line: 1, column: 1, start: 0, end: 5 },
        },
      },
    ],
    { direction: "ltr" },
  );
  assert.deepEqual(unresolvedStyle, []);
  assert.equal(style[0].value.layers[0].paint.kind, "meshGradient");
  assert.equal(style[0].value.layers[0].size, undefined);
});

test("a SwiftUI mesh converts when its rows and columns are straight", () => {
  const mesh = {
    width: 2,
    height: 2,
    points: [place(0, 0), place(1, 0), place(0, 1), place(1, 1)],
    colors: [RED, BLUE, BLUE, RED],
    background: [0, 0, 0, 255],
    smoothsColors: true,
  };
  const { layers } = swiftMesh(mesh);
  assert.deepEqual(
    layers.map(({ paint }) => paint.kind),
    ["solid", "meshGradient"],
  );
  assert.equal(layers[1].paint.curve, "smoothLevel");
  assert.equal(swiftMesh({ ...mesh, background: [0, 0, 0, 0] }).layers.length, 1);
  assert.equal(swiftMesh({ ...mesh, points: [...mesh.points.slice(0, 3), place(1, 0.9)] }), undefined);
});
