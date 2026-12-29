import { convertElement } from "../../adapters/native-map/offline-styles.mts";
import { controlTree } from "../../adapters/native-map/controls.mts";
import assert from "node:assert/strict";
import test from "node:test";
import { convertDrawing } from "./drawing.mjs";

const swift = (name, value) => ({
  platform: "macOS",
  path: `SwiftUICore.GraphicsContext.${name}`,
  value,
});
const compose = (path, value) => ({
  platform: "Compose",
  path: `androidx.compose.ui.${path}`,
  value,
});
const flutter = (path, value) => ({ platform: "Flutter", path, value });
const fill = (color = "#ff0000", paint = {}) =>
  compose("graphics.Canvas.drawRect", {
    rect: { left: 1, top: 2, right: 5, bottom: 6 },
    paint: { color, ...paint },
  });
const size = { width: 40, height: 20 };
const draw = (...facts) => convertDrawing(facts, size);
const ops = (drawing) => drawing.commands.map((command) => command.op);
const layers = (drawing) =>
  drawing.commands.filter((command) => command.op === "beginLayer");
const add = (filter, options) =>
  swift("addFilter(_:options:)", { filter, options });
const scale = (x, y) => swift("scaleBy(x:y:)", { x, y });
const save = { path: "save" };
const restore = { path: "restore" };

test("a filter works on every later operation alone, in the space where it was added", () => {
  const drawing = draw(
    scale(2, 2),
    add({ kind: "shadow", color: "#0000ff", radius: 3, x: 1, y: 0 }),
    scale(2, 1),
    fill("#ff0000", { alpha: 0.5, blend: "multiply" }),
    fill(),
  );
  const [first, second] = layers(drawing);
  assert.equal(layers(drawing).length, 2);
  assert.deepEqual([first.opacity, first.blend], [0.5, "multiply"]);
  assert.deepEqual([second.opacity, second.blend], [1, "source-over"]);
  assert.deepEqual(first.filters, [
    { kind: "shadow", color: "#0000ffff", stdDeviation: 6, dx: 2, dy: 0 },
  ]);
  const painted = drawing.commands.filter((command) => command.op === "fill");
  assert.deepEqual(
    painted.map(({ paint }) => [paint.opacity, paint.blend]),
    [
      [1, "source-over"],
      [1, "source-over"],
    ],
  );
});

test("the filter added last works first, and a clip cuts at its own place among them", () => {
  const drawing = draw(
    add({ kind: "blur", radius: 1 }),
    swift("clip(to:style:)", {
      path: {
        segments: [
          { op: "addRect", rect: { left: 0, top: 0, right: 9, bottom: 9 } },
        ],
      },
    }),
    add({ kind: "brightness", amount: 0.25 }),
    fill(),
  );
  assert.deepEqual(ops(drawing), [
    "save",
    "setTransform",
    "beginLayer",
    "setTransform",
    "clip",
    "setTransform",
    "beginLayer",
    "setTransform",
    "fill",
    "endLayer",
    "endLayer",
    "restore",
  ]);
  assert.deepEqual(
    layers(drawing).map((layer) => layer.filters[0].kind),
    ["blur", "colorMatrix"],
  );
});

test("a layer is filtered as one, and what is drawn in it starts without filters", () => {
  const drawing = draw(
    save,
    add({ kind: "blur", radius: 1 }),
    swift("drawLayer(content:)", {}),
    fill(),
    fill(),
    restore,
    restore,
    fill(),
  );
  assert.equal(layers(drawing).filter((layer) => layer.filters).length, 1);
  assert.equal(layers(drawing).length, 2);
  assert.equal(ops(drawing).at(-1), "fill");
});

test("the shadow of what is empty takes the alpha of the shape's color", () => {
  const drawing = draw(
    add({
      kind: "shadow",
      color: "#0000ff",
      radius: 0,
      options: ["invertsAlpha"],
    }),
    fill("#ff000080"),
  );
  const shade = layers(drawing).find((layer) => layer.filters);
  assert.deepEqual(shade.filters[0], {
    kind: "shadow",
    color: "#0000ff80",
    stdDeviation: 0,
    dx: 0,
    dy: 0,
    only: true,
    inverted: true,
  });
  const colors = drawing.commands
    .filter((command) => command.op === "fill")
    .map((command) => command.paint.source.color);
  assert.deepEqual(colors, ["#ff0000ff", "#ff000080"]);
});

test("a clip to a layer keeps or removes the alpha of what the layer draws", () => {
  const drawing = draw(
    swift("clipToLayer(opacity:options:)", {
      opacity: 0.5,
      options: ["inverse"],
      facts: [fill("#00ff00")],
    }),
    fill(),
  );
  assert.deepEqual(
    layers(drawing).map(({ opacity, blend }) => [opacity, blend]),
    [
      [1, "source-over"],
      [0.5, "destination-out"],
    ],
  );
});

test("the color filters are the measured matrices", () => {
  const values = (filter) =>
    layers(draw(add(filter), fill()))[0].filters[0].values;
  const apply = (filter, color) =>
    [0, 1, 2].map((row) => {
      const m = values(filter).slice(row * 5, row * 5 + 5);
      return Math.round(
        255 * (m[0] * color[0] + m[1] * color[1] + m[2] * color[2] + m[4]),
      );
    });
  // What SwiftUI drew for the color 0.6 0.3 0.3 on macOS 26.
  const measured = [
    [{ kind: "brightness", amount: 0.2 }, [204, 128, 128]],
    [{ kind: "contrast", amount: 1.5 }, [166, 51, 51]],
    [{ kind: "saturation", amount: 0.5 }, [123, 85, 85]],
    [{ kind: "grayscale", amount: 1 }, [93, 93, 93]],
    [{ kind: "hueRotation", angle: Math.PI / 2 }, [77, 104, 33]],
    [{ kind: "colorInvert", amount: 0.25 }, [140, 102, 102]],
    [{ kind: "colorMultiply", color: [128, 64, 255, 128] }, [77, 19, 77]],
  ];
  for (const [filter, expected] of measured)
    for (const [at, value] of apply(filter, [0.6, 0.3, 0.3]).entries())
      assert.ok(Math.abs(value - expected[at]) <= 1, `${filter.kind} ${value}`);
});

test("what is drawn under a projective matrix is a layer seen through it", () => {
  // Compose's Matrix with Perspective0 = 0.01, after a move by 10.
  const matrix = [1, 0, 0, 0.01, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
  const drawing = draw(
    save,
    compose("graphics.Canvas.translate", { x: 10, y: 0 }),
    compose("graphics.Canvas.concat", { matrix }),
    fill(),
    restore,
    fill(),
  );
  assert.deepEqual(ops(drawing), [
    "save",
    "transform",
    "beginLayer",
    "fill",
    "endLayer",
    "restore",
    "fill",
  ]);
  const p = layers(drawing)[0].projection;
  // The point at 10 stays, the one at 30 comes to 10 + 20 / 1.2.
  const at = (x) => (p[0] * x + p[2]) / (p[6] * x + p[8]);
  assert.ok(Math.abs(at(10) - 10) < 1e-9);
  assert.ok(Math.abs(at(30) - (10 + 20 / 1.2)) < 1e-9);
  const flat = draw(
    compose("graphics.Canvas.concat", {
      matrix: [2, 0, 5, 0, 0, 3, 7, 0, 1, 1, 1, 0, 4, 6, 9, 1],
    }),
  );
  assert.deepEqual(flat.commands[0].matrix, [2, 0, 0, 3, 4, 6]);
});

test("the content is drawn once, over its backgrounds and under its foregrounds", () => {
  const facts = [fill()];
  const painter = "widgets.CustomPaint.foregroundPainter";
  assert.deepEqual(ops(draw(flutter(painter, { facts }))), [
    "content",
    "save",
    "fill",
    "restore",
  ]);
  const both = draw(
    compose("text.DrawAnnotation.drawBehind", {
      facts,
      bounds: [
        { left: 3, top: 4 },
        { left: 0, top: 20 },
      ],
    }),
    compose("text.DrawAnnotation.drawOver", { facts }),
  );
  assert.equal(ops(both).filter((op) => op === "content").length, 1);
  assert.equal(ops(both).indexOf("content"), 8);
  assert.deepEqual(both.commands[1].matrix, [1, 0, 0, 1, 3, 4]);
  const own = draw(
    fill(),
    compose("graphics.drawscope.ContentDrawScope.drawContent", {}),
    fill(),
  );
  assert.deepEqual(ops(own), ["fill", "content", "fill"]);
});

test("the calls of a Flutter painter draw as Skia draws them", () => {
  const call = (name, value = {}) => flutter(`dart:ui.Canvas.${name}`, value);
  const rect = { left: 0, top: 0, right: 40, bottom: 20 };
  const paint = { color: "#336699" };
  const line = { segments: ["moveTo", "lineTo"].map((op, i) => ({ op, x: 9 * i, y: 9 * i })) };
  const shapes = draw(
    call("save"),
    call("translate", { x: 4, y: 2 }),
    call("rotate", { angle: Math.PI / 2 }),
    call("scale", { x: 2 }),
    call("skew", { x: 0.5, y: 0 }),
    call("clipRect", { rect }),
    call("drawRect", { rect, paint }),
    call("drawRRect", { rect, rx: 4, ry: 4, paint }),
    call("drawOval", { rect, paint }),
    call("drawCircle", { center: { x: 9, y: 9 }, radius: 4, paint }),
    call("drawArc", { rect, start: 0, sweep: Math.PI, useCenter: true, paint }),
    call("drawLine", { from: { x: 0, y: 0 }, to: { x: 9, y: 9 }, paint }),
    call("drawPath", { path: line, paint: { ...paint, style: "stroke", strokeWidth: 2 } }),
    call("drawColor", { color: "#ffffff" }),
    call("restore"),
  );
  assert.equal(shapes.commands.some(({ op }) => op === "unsupported"), false);
  assert.equal(shapes.commands.filter(({ op }) => op === "fill").length, 6);
  assert.equal(shapes.commands.filter(({ op }) => op === "stroke").length, 2);
  // The angles of `dart:ui` are radians: a quarter turn.
  assert.deepEqual(shapes.commands[3].matrix.map((n) => Number(n.toFixed(6)) + 0), [0, 1, -1, 0, 0, 0]);
});

test("particles are turned and tinted sprites, as many as were spawned", () => {
  const atlas = { width: 8, height: 8, sprites: [{ rect: { left: 0, top: 0, right: 8, bottom: 8 }, asset: "dot.png" }] };
  const one = { centerX: 10, centerY: 10, width: 4, height: 4 };
  const drawn = (more) =>
    ops(draw({ platform: "Compose", path: "androidx.compose.foundation.particles.ParticlesKt.particles", value: { atlas, particles: [one, { ...one, color: "#ff0000" }], ...more } }));
  assert.deepEqual(drawn({}).filter((op) => ["image", "fill"].includes(op)), ["image", "image", "fill"]);
  assert.equal(drawn({ maxParticles: 1 }).filter((op) => op === "image").length, 1);
  assert.equal(drawn({ emitter: { particlesPerSecond: 2 }, seconds: 0.4 }).length, 0);
  assert.deepEqual(drawn({ particles: undefined }), ["unsupported"]);
});

test("a shader mask is a paint over the content in one layer", () => {
  const mask = draw(
    flutter("rendering.ShaderMaskLayer.shader", {
      rect: { left: 0, top: 0, right: 40, bottom: 20 },
      shader: {
        kind: "linear",
        from: { x: 0, y: 0 },
        to: { x: 40, y: 0 },
        colors: ["#000000", "#ffffff"],
      },
    }),
  );
  assert.deepEqual(ops(mask), ["beginLayer", "content", "fill", "endLayer"]);
  assert.equal(mask.commands[2].paint.blend, "modulate");
});

test("a linear canvas mixes its colors in linear light", () => {
  const mode = (value) => ({
    platform: "macOS",
    path: "SwiftUICore.Canvas.colorMode",
    value,
  });
  assert.equal(
    draw(mode({ mode: "linear" }), fill()).colorSpace,
    "srgb-linear",
  );
  assert.equal(draw(mode({ mode: "nonLinear" }), fill()).colorSpace, undefined);
});

test("a rounded superellipse clips a Flutter layer", () => {
  const { commands } = convertDrawing(
    [
      {
        platform: "Flutter",
        path: "rendering.ClipRSuperellipseLayer.clipRSuperellipse",
        value: {
          path: {
            segments: [
              {
                op: "addRSuperellipse",
                rect: { left: 2, top: 0, right: 42, bottom: 40 },
                radii: [{ x: 10, y: 10 }],
              },
            ],
          },
        },
      },
    ],
    { width: 44, height: 40 },
  );
  assert.equal(commands[0].op, "clip");
  assert.deepEqual(commands[0].path.segments[0], { kind: "move", x: 22, y: 0 });
});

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

test("a mesh paint keeps its opacity", () => {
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
