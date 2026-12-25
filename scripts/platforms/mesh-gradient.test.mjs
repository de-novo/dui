import { convertElement } from "./convert.mjs";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { controlTree } from "../../adapters/native-map/controls.mjs";
import { meshSource } from "../../adapters/native-map/mesh-gradient.mjs";
import { convertDrawing } from "./drawing.mjs";

const fixture = new URL("../../fixtures/mesh-gradients/swiftui.json", import.meta.url);
const { cases } = JSON.parse(readFileSync(fixture, "utf8"));

const point = ([x, y]) => ({ x, y });
const four = [
  [255, 0, 0, 255],
  [0, 255, 0, 255],
  [0, 0, 255, 255],
  [255, 255, 255, 255],
];
const patch = (points, more = {}) => ({
  width: 2,
  height: 2,
  points: points.map(point),
  colors: four,
  ...more,
});
const SQUARE = [
  [0, 0],
  [40, 0],
  [0, 40],
  [40, 40],
];

// The painter's test compares the same paints with the pixels SwiftUI drew
// (adapters/render-gpui/src/gradient/mesh/tests.rs).
test("the meshes SwiftUI drew convert to the paints of the fixture", () => {
  assert.equal(Object.keys(cases).length, 7);
  for (const [name, { given, source }] of Object.entries(cases))
    assert.deepEqual(meshSource(given), source, name);
});

test("a side without handles leaves its point along the bisector", () => {
  const points = [
    [0, 0],
    [3, 0],
    [3, 4],
    [0, 9],
    [6, 9],
    [9, 9],
  ];
  const { gradient } = meshSource({ ...patch(points), width: 3, colors: [...four, ...four].slice(0, 6) });
  const [first, middle] = gradient.points;
  assert.deepEqual(Object.keys(first), ["x", "y", "color"]);
  // From (3, 0) the way back is level and the way on goes down: the bisector is a diagonal.
  const reach = Math.SQRT1_2 / 3;
  assert.ok(Math.abs(middle.right.x * 9 - 4 * reach) < 1e-4);
  assert.ok(Math.abs(middle.right.y * 9 - 4 * reach) < 1e-4);
  assert.ok(Math.abs(middle.left.x * 9 + 3 * reach) < 1e-4);
  assert.equal(middle.bottom, undefined);
});

test("a background lies under the mesh and a paint keeps its opacity", () => {
  const { kind, destination, source } = meshSource(patch(SQUARE, { background: [0, 0, 0, 255] }));
  assert.deepEqual([kind, destination.color, source.kind], ["composite", "#000000ff", "meshGradient"]);
  const [fill] = convertDrawing(
    [
      {
        platform: "Compose",
        path: "androidx.compose.ui.graphics.Canvas.drawRect",
        value: {
          rect: { left: 0, top: 0, right: 40, bottom: 40 },
          paint: { shader: { kind: "mesh", ...patch(SQUARE) }, alpha: 0.5 },
        },
      },
    ],
    { width: 40, height: 40 },
  ).commands;
  assert.deepEqual([fill.paint.source.kind, fill.paint.opacity], ["meshGradient", 0.5]);
  assert.match(meshSource(patch([])), /a point for each/);
});

test("a mesh gradient view fills its whole box", () => {
  const view = (given) =>
    controlTree(
      {
        platform: "macos",
        type: "SwiftUICore.MeshGradient",
        arguments: { width: 2, height: 2, ...given },
        location: { file: "test", line: 1, column: 1 },
      },
      () => ({ style: [] }),
    );
  const places = SQUARE.map(([x, y]) => [x / 40, y / 40]);
  const { style } = view({ points: places, colors: four });
  assert.deepEqual(
    style.map(({ property, value }) => [property, value.value, value.unit]),
    [
      ["width", 100, "percent"],
      ["height", 100, "percent"],
      ["fillLayers", undefined, undefined],
    ],
  );
  const same = { locations: { points: places }, resolvedColors: four };
  assert.deepEqual(view(same).style, style);
  // Handles at the points themselves bend nothing, but the colors run slowly there.
  const bezierPoints = places.map((position) => ({ arguments: { position } }));
  const held = view({ bezierPoints, colors: four }).style[2].value.layers[0].paint;
  assert.deepEqual(held.points[0].right, { x: 0, y: 0 });
  assert.match(view({ colors: four }).unresolvedStyle[0].reason, /colors/);
});

test("a mesh painter fills its box at any scale", () => {
  const vertices = [
    { row: 0, column: 0, position: { x: 0, y: 0 }, color: [255, 0, 0, 255] },
    { row: 0, column: 1, position: { x: 1, y: 0 }, color: [0, 0, 255, 255] },
  ];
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
