import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { controlTree } from "../../adapters/native-map/controls.mjs";
import { meshSource } from "../../adapters/native-map/mesh-gradient.mjs";
import { convertDrawing } from "./drawing.mjs";

const recorded = new URL("../../rules/controls/measured/swiftui-drawing.v1.json", import.meta.url);
const { meshes } = JSON.parse(readFileSync(recorded, "utf8")).measured;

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
const BENT = [
  [4, 2],
  [36, 10],
  [2, 38],
  [30, 30],
];

const channels = (text) => [1, 3, 5, 7].map((at) => parseInt(text.slice(at, at + 2), 16));
const area = (a, b, c) => (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);

/** The color a mesh paint gives at a point, as a renderer reads it (opaque colors). */
function shownAt({ points, colors, triangles }, p) {
  for (const corners of triangles.toReversed()) {
    const [a, b, c] = corners.map((index) => points[index]);
    const whole = area(a, b, c);
    const shares = [area(p, b, c), area(a, p, c), area(a, b, p)].map((part) => part / whole);
    if (whole === 0 || shares.some((share) => share < -1e-9)) continue;
    const inks = corners.map((index) => channels(colors[index]));
    return [0, 1, 2, 3].map((channel) =>
      inks.reduce((sum, ink, at) => sum + ink[channel] * shares[at], 0),
    );
  }
  return [0, 0, 0, 0];
}

/** The most a converted mesh is away from the recorded pixels it covers whole. */
function farthest(shader, places, pixels) {
  const mesh = meshSource(shader);
  const at = places.flatMap((y) => places.map((x) => [x + 0.5, y + 0.5]));
  const away = at.map((place, index) => {
    const [given, wanted] = [shownAt(mesh, place), pixels[index]];
    if (given[3] < 255 || wanted[3] < 255) return 0;
    return Math.max(...given.map((value, k) => Math.abs(value - wanted[k])));
  });
  return Math.max(...away);
}

test("a mesh has the colors SwiftUI draws", () => {
  const places = [5, 15, 25, 35];
  for (const [name, points] of [
    ["square", SQUARE],
    ["bent", BENT],
  ])
    for (const smoothsColors of [false, true]) {
      const pixels = meshes[name + (smoothsColors ? " smoothed" : "")];
      const away = farthest(patch(points, { smoothsColors }), places, pixels);
      assert.ok(away <= 3, `${name} ${smoothsColors}: ${away}`);
    }
});

test("inner lines bend, handles steer the sides, and colors can mix in Oklab", () => {
  const places = [40, 120, 200, 280, 360];
  const shades = [0, 0.9, 0.2, 0.5, 0.1, 0.8, 1, 0.3, 0.6].map((value) =>
    [value, 1 - value, 0.2, 1].map((part) => 255 * part),
  );
  const points = [0, 200, 400].flatMap((y) => [0, 200, 400].map((x) => ({ x, y })));
  points[4] = { x: 280, y: 160 };
  const moved = { width: 3, height: 3, points, colors: shades };
  const name = "inner point moved";
  assert.ok(farthest(moved, places, meshes[name]) <= 3);
  const perceptual = { ...moved, colorSpace: "perceptual" };
  const away = farthest(perceptual, places, meshes[`${name}, perceptual`]);
  assert.ok(away <= 5, String(away));
  const ways = [
    [
      [80, 80],
      [40, 80],
      [80, 40],
      [160, 0],
      [40, 160],
    ],
    [
      [320, 80],
      [240, 120],
      [320, 40],
      [360, 80],
      [360, 200],
    ],
    [
      [80, 320],
      [40, 320],
      [120, 240],
      [160, 360],
      [80, 360],
    ],
    [
      [320, 320],
      [200, 280],
      [280, 280],
      [360, 320],
      [320, 360],
    ],
  ];
  const handled = patch([], {
    colors: shades.slice(0, 4),
    smoothsColors: false,
    points: ways.map(([place, ...handles]) => {
      const [leading, top, trailing, bottom] = handles.map(point);
      return { ...point(place), leading, top, trailing, bottom };
    }),
  });
  assert.ok(farthest(handled, places, meshes.handles) <= 3);
});

test("a flat patch is two triangles and a background lies under the mesh", () => {
  const level = [0, 100, 50, 150].map((value) => [value, value, value, 255]);
  const flat = { smoothsColors: false, colors: level };
  assert.equal(meshSource(patch(BENT, flat)).triangles.length, 2);
  const { kind, destination, source } = meshSource(
    patch(SQUARE, { ...flat, background: [0, 0, 0, 255] }),
  );
  assert.deepEqual([kind, destination.color, source.kind], ["composite", "#000000ff", "mesh"]);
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
  assert.deepEqual([fill.paint.source.kind, fill.paint.opacity], ["mesh", 0.5]);
  assert.match(meshSource(patch([])), /a point for each/);
});

test("a mesh gradient view is a drawing over its whole box", () => {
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
  const { drawing, style } = view({ points: places, colors: four });
  assert.deepEqual([drawing.width, drawing.height], [1, 1]);
  assert.deepEqual(
    style.map(({ property, value }) => [property, value.value, value.unit]),
    [
      ["width", 100, "percent"],
      ["height", 100, "percent"],
    ],
  );
  const same = { locations: { points: places }, resolvedColors: four };
  assert.deepEqual(view(same).drawing, drawing);
  // Handles at the points themselves bend nothing.
  const bezierPoints = places.map((position) => ({ arguments: { position } }));
  assert.ok(view({ bezierPoints, colors: four }).drawing);
  assert.match(view({ colors: four }).unresolvedStyle[0].reason, /colors/);
});
