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

/** The premultiplied color a linear gradient fill gives at `p` (pad spread). */
function gradientAt(paint, p) {
  const { x0, y0, x1, y1, stops } = paint.source;
  const [dx, dy] = [x1 - x0, y1 - y0];
  const t = Math.min(
    1,
    Math.max(0, ((p.x - x0) * dx + (p.y - y0) * dy) / (dx * dx + dy * dy)),
  );
  const channel = (c, k) => parseInt(c.slice(1 + 2 * k, 3 + 2 * k), 16);
  const [a, b] = stops.map((s) => s.color);
  const alpha = (channel(a, 3) * (1 - t) + channel(b, 3) * t) / 255;
  return [0, 1, 2].map((k) => channel(b, k) * alpha);
}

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

test("the added gradients give each point its barycentric color", () => {
  const commands = draw({
    mode: "triangles",
    positions,
    colors,
    colorBlend: "dst",
  });
  assert.deepEqual(commands[0], {
    op: "beginLayer",
    opacity: 1,
    blend: "source-over",
  });
  const fills = commands.filter((c) => c.op === "fill");
  assert.equal(fills.length, 3);
  assert(fills.every((f) => f.paint.blend === "lighter"));
  // The centroid weighs each vertex by a third; a vertex keeps its own color.
  for (const [p, want] of [
    [{ x: 50, y: 110 / 3 }, [85, 85, 85]],
    [{ x: 10, y: 10 }, [255, 0, 0]],
    [{ x: 70, y: 50 }, [0, 127.5, 127.5]],
  ]) {
    const sum = fills
      .map((f) => gradientAt(f.paint, p))
      .reduce((a, b) => a.map((v, k) => v + b[k]));
    sum.forEach((v, k) =>
      assert(Math.abs(v - want[k]) < 1e-6, `${v} at ${p.x},${p.y}`),
    );
  }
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
  assert.match(
    reason({ colors: ["#ff000080", "#00ff00", "#0000ff"] }),
    /alpha/,
  );
  assert.match(
    reason({ textureCoordinates: [0, 0, 1, 0] }),
    /texture coordinate/,
  );
  assert.match(
    reason({
      positions: [10, 10, 90, 10, 50, 90, 20, 20, 80, 20, 50, 80],
      colors: [...colors, ...colors],
    }),
    /overlap/,
  );
  // A strip's neighbours share an edge and do not overlap.
  const strip = draw({
    mode: "triangleStrip",
    positions: [0, 0, 0, 50, 50, 0, 50, 50],
    colors: [...colors, "#ffffff"],
  });
  assert.equal(strip.filter((c) => c.op === "fill").length, 6);
});
