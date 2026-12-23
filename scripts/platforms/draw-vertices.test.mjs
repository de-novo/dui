import assert from "node:assert/strict";
import test from "node:test";
import { triangles } from "./draw-vertices.mjs";
import { convertDrawing } from "./drawing.mjs";

const path = "androidx.compose.ui.graphics.Canvas.drawVertices";
const draw = (value) =>
  convertDrawing([{ platform: "Compose", path, value }], {
    width: 100,
    height: 100,
  }).commands;
const positions = [10, 10, 90, 10, 50, 90];
const colors = ["#ff0000", "#00ff00", "#0000ff"];

test("the modes make triangles of consecutive vertices", () => {
  assert.deepEqual(triangles("triangles", 7), [
    [0, 1, 2],
    [3, 4, 5],
  ]);
  assert.deepEqual(triangles("triangleStrip", 4), [
    [0, 1, 2],
    [1, 2, 3],
  ]);
  assert.deepEqual(triangles("triangleFan", 4), [
    [0, 1, 2],
    [0, 2, 3],
  ]);
});

test("the triangles are one fill with a color at each corner", () => {
  const [fill, ...rest] = draw({ mode: "triangles", positions, colors });
  assert.deepEqual(rest, []);
  assert.deepEqual(fill.paint.source, {
    kind: "mesh",
    points: [
      [10, 10],
      [90, 10],
      [50, 90],
    ],
    colors: ["#ff0000ff", "#00ff00ff", "#0000ffff"],
    triangles: [[0, 1, 2]],
  });
  // Two triangles that go around in opposite ways do not cut a hole where they overlap.
  const [both] = draw({
    positions: [...positions, 20, 10, 60, 80, 80, 10],
    colors: [...colors, ...colors],
  });
  const turns = [0, 4].map((start) => {
    const [a, b, c] = both.path.segments.slice(start, start + 3);
    return Math.sign((b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x));
  });
  assert.deepEqual(turns, [1, 1]);
});

test("the paint meets the colors by the documented blend", () => {
  const paint = { color: [0, 0, 0, 255] };
  const src = draw({ positions, colors, colorBlend: "src", paint });
  assert.deepEqual(
    src.map((c) => c.op),
    ["fill"],
  );
  const multiplied = draw({ positions, colors, colorBlend: "multiply", paint });
  assert.equal(multiplied.at(-2).paint.blend, "multiply");
  assert.equal(multiplied.at(-1).op, "endLayer");
});

test("texture coordinates place the paint's shader on each triangle", () => {
  const paint = {
    alpha: 0.5,
    shader: { kind: "image", image: { asset: "a.png" } },
  };
  const commands = draw({
    positions: [10, 10, 90, 10, 10, 90],
    colors,
    colorBlend: "src",
    textureCoordinates: [0, 0, 40, 0, 0, 20],
    paint,
  });
  assert.deepEqual(
    commands.map(({ op }) => op),
    ["beginLayer", "save", "transform", "fill", "restore", "endLayer"],
  );
  assert.equal(commands[0].opacity, 0.5);
  assert.deepEqual(commands[2].matrix, [2, 0, 0, 4, 10, 10]);
  assert.deepEqual(commands[3].path.segments[1], { kind: "line", x: 40, y: 0 });
  assert.equal(commands[3].paint.source.kind, "image");
});

test("what a sum cannot draw is reported by name", () => {
  const reason = (value) => draw({ positions, colors, ...value })[0].reason;
  assert.match(reason({ colors: ["#ff000080", "#00ff00", "#0000ff"] }), /alpha/);
  assert.match(reason({ textureCoordinates: [0, 0, 1, 0] }), /texture coordinate/);
  const piled = [10, 10, 90, 10, 50, 90, 20, 20, 80, 20, 50, 80];
  assert.match(
    reason({
      positions: piled,
      colors: [...colors, ...colors],
      textureCoordinates: piled,
      colorBlend: "src",
    }),
    /overlap/,
  );
  // A strip's neighbours share an edge and do not overlap.
  const strip = draw({
    mode: "triangleStrip",
    positions: [0, 0, 0, 50, 50, 0, 50, 50],
    colors: [...colors, "#ffffff"],
  });
  assert.deepEqual(strip[0].paint.source.triangles, [
    [0, 1, 2],
    [3, 4, 5],
  ]);
});
