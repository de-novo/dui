import assert from "node:assert/strict";
import test from "node:test";
import rules from "../../rules/input/drawing.v1.json" with { type: "json" };
import { convertDrawing, ruleFor, symbol } from "./drawing.mjs";

const scope = "androidx.compose.ui.graphics.drawscope.DrawScope";
const canvas = "androidx.compose.ui.graphics.Canvas";
const fact = (path, value) => ({ platform: "Compose", path, value });
const rect = { left: 10, top: 20, right: 50, bottom: 40 };
const red = { color: [255, 0, 0, 255] };

test("the rules name each API once, with a known operation", () => {
  const inputs = rules.entries.map((entry) => entry.input);
  assert.equal(new Set(inputs).size, inputs.length);
  const ops = new Set([
    "save",
    "restore",
    "saveLayer",
    "translate",
    "scale",
    "rotate",
    "skew",
    "concat",
    "clipRect",
    "clipPath",
    "inset",
    "outline",
    "rect",
    "roundRect",
    "oval",
    "circle",
    "arc",
    "line",
    "path",
    "strokePath",
    "color",
    "text",
    "image",
    "vectorImage",
    "textBox",
    "glyphs",
    "contentsFormat",
    "points",
    "particles",
    "vertices",
    "rectFrame",
    "drawLayer",
    "content",
    "background",
    "foreground",
    "contentMask",
    "calls",
    "pattern",
    "addFilter",
    "clipToLayer",
    "colorMode",
    "dropShadow",
    "innerShadow",
  ]);
  for (const entry of rules.entries) assert(ops.has(entry.op), entry.input);
});

test("mangled Kotlin overloads find their rule", () => {
  assert.equal(
    symbol(`${scope}.drawRect-n-J9OG0$default`),
    `${scope}.drawRect`,
  );
  assert.equal(
    ruleFor("Compose", `${scope}.drawArc-illE91I`).angles,
    "degrees",
  );
});

test("shapes become paths painted by their style", () => {
  const drawing = convertDrawing(
    [
      fact(`${scope}.drawRect-n-J9OG0`, {
        rect,
        paint: { ...red, alpha: 0.5 },
      }),
      fact(`${scope}.drawCircle`, {
        center: { x: 5, y: 5 },
        radius: 4,
        paint: {
          ...red,
          style: "stroke",
          strokeWidth: 2,
          cap: "round",
          dash: { intervals: [3, 1], phase: 1 },
        },
      }),
    ],
    { width: 100, height: 60 },
  );
  assert.equal(drawing.source, "compose-draw-scope");
  const [fill, stroke] = drawing.commands;
  assert.equal(fill.op, "fill");
  assert.deepEqual(fill.paint, {
    source: { kind: "color", color: "#ff0000ff" },
    opacity: 0.5,
    blend: "source-over",
  });
  assert.deepEqual(fill.path.segments[2], { kind: "line", x: 50, y: 40 });
  assert.equal(stroke.op, "stroke");
  assert.deepEqual(stroke.stroke, {
    width: 2,
    cap: "round",
    join: "miter",
    miterLimit: 4,
    dash: [3, 1],
    dashOffset: 1,
  });
  assert.equal(stroke.path.segments[0].kind, "arc");
});

test("arcs take the API's angle unit and a center when asked", () => {
  const [fill] = convertDrawing(
    [
      fact(`${scope}.drawArc`, {
        rect,
        start: 90,
        sweep: -180,
        useCenter: true,
        paint: red,
      }),
    ],
    { width: 100, height: 60 },
  ).commands;
  const arc = fill.path.segments[1];
  assert.equal(fill.path.segments[0].kind, "move");
  assert.ok(
    Math.abs(arc.start - Math.PI / 2) < 1e-12 &&
      Math.abs(arc.end + Math.PI / 2) < 1e-12,
  );
  assert.equal(arc.counterclockwise, true);
});

test("a layer ends at the restore of its save, and open saves are closed", () => {
  const ops = convertDrawing(
    [
      fact(`${canvas}.saveLayer`, { alpha: 0.5 }),
      fact(`${canvas}.rotate`, { angle: 90, pivot: { x: 10, y: 10 } }),
      fact(`${canvas}.restore`, {}),
      fact(`${canvas}.save`, {}),
      fact(`${canvas}.skew`, { x: 45, y: 0 }),
    ],
    { width: 100, height: 60 },
  ).commands.map((command) => command.op);
  assert.deepEqual(ops, [
    "save",
    "beginLayer",
    "transform",
    "transform",
    "transform",
    "endLayer",
    "restore",
    "save",
    "transform",
    "restore",
  ]);
});

test("what the model cannot express is named", () => {
  const commands = convertDrawing(
    [
      fact(`${canvas}.enableZ`, {}),
      fact(`${canvas}.clipRect`, { rect, op: "union" }),
      fact(`${scope}.drawPath`, {
        path: { segments: [{ op: "conicTo" }] },
        paint: red,
      }),
    ],
    { width: 100, height: 60 },
  ).commands;
  assert.deepEqual(
    commands.map((command) => [command.op, command.name]),
    [
      ["unsupported", `${canvas}.enableZ`],
      ["unsupported", "clipRect"],
      ["unsupported", "path"],
    ],
  );
});

const vnode = "androidx.compose.ui.graphics.vector.VNode.draw";

test("a vector image draws its groups and paths scaled from the viewport", () => {
  const drawing = convertDrawing(
    [
      fact(vnode, {
        rect: { left: 0, top: 0, right: 48, bottom: 48 },
        viewport: { width: 24, height: 24 },
        root: {
          children: [
            {
              group: {
                rotation: 90,
                pivot: { x: 12, y: 12 },
                clip: { data: "M0 0H24V12H0z" },
                children: [
                  {
                    path: {
                      path: { data: "M2 2h20v20H2z", fillType: "evenodd" },
                      fill: red,
                      fillAlpha: 0.5,
                      stroke: { color: [0, 0, 255, 255] },
                      strokeWidth: 2,
                      cap: "round",
                    },
                  },
                ],
              },
            },
          ],
        },
      }),
    ],
    { width: 48, height: 48 },
  );
  const ops = drawing.commands.map((command) => command.op);
  assert.deepEqual(ops, [
    "save",
    "transform",
    "transform",
    "save",
    "transform",
    "clip",
    "fill",
    "stroke",
    "restore",
    "restore",
  ]);
  assert.deepEqual(drawing.commands[2].matrix, [2, 0, 0, 2, 0, 0]);
  // Rotation about the pivot: T(p) R T(-p).
  const [a, b, c, d, e, f] = drawing.commands[4].matrix;
  assert.deepEqual(
    [a, b, c, d, e, f].map((n) => Math.round(n * 1e9) / 1e9),
    [0, 1, -1, 0, 24, 0],
  );
  assert.equal(drawing.commands[6].fillRule, "evenodd");
  assert.equal(drawing.commands[6].paint.opacity, 0.5);
  assert.equal(drawing.commands[7].stroke.width, 2);
  assert.equal(drawing.commands[7].stroke.cap, "round");
});

test("a tinted vector image keeps its shape in the tint color", () => {
  const drawing = convertDrawing(
    [
      fact(vnode, {
        rect,
        viewport: { width: 4, height: 2 },
        alpha: 0.5,
        tint: { color: [0, 128, 0, 255] },
        root: {
          children: [{ path: { path: { data: "M0 0h4v2z" }, fill: red } }],
        },
      }),
    ],
    { width: 60, height: 60 },
  );
  const layer = drawing.commands.find((command) => command.op === "beginLayer");
  assert.equal(layer.opacity, 0.5);
  const tint = drawing.commands
    .filter((command) => command.op === "fill")
    .at(-1);
  assert.equal(tint.paint.blend, "source-in");
  assert.equal(tint.paint.source.color, "#008000ff");
});

test("what a vector image needs beyond the model is reported by name", () => {
  const reasons = (path) =>
    convertDrawing(
      [
        fact(vnode, {
          rect,
          viewport: { width: 4, height: 2 },
          root: { children: [{ path }] },
        }),
      ],
      { width: 60, height: 60 },
    )
      .commands.filter((command) => command.op === "unsupported")
      .map((command) => command.reason);
  assert.deepEqual(
    reasons({
      path: { data: "M0 0h4" },
      fill: red,
      stroke: red,
      trimEnd: 0.5,
      strokeWidth: 1,
    }),
    ["a filled trimmed vector path is not modeled"],
  );
  assert.deepEqual(
    reasons({
      path: { data: "M0 0h4M0 1h4" },
      stroke: red,
      trimEnd: 0.5,
      strokeWidth: 1,
    }),
    ["a trimmed vector path of more than one contour is not modeled"],
  );
  assert.deepEqual(reasons({ path: { data: "M0 0h4" }, stroke: red }), [
    "a hairline stroke (width 0) is not modeled",
  ]);
});

test("recorded paths take path data nodes and strings", () => {
  const drawing = convertDrawing(
    [
      fact(`${scope}.drawPath`, {
        path: {
          segments: [
            { op: "moveTo", x: 0, y: 0 },
            { op: "relativeHorizontalTo", x: 5 },
            { op: "svg", data: "M10 10v5" },
            { op: "relativeReflectiveQuadTo", x: 1, y: 1 },
          ],
        },
        paint: red,
      }),
    ],
    { width: 60, height: 60 },
  );
  assert.deepEqual(drawing.commands[0].path.segments, [
    { kind: "move", x: 0, y: 0 },
    { kind: "line", x: 5, y: 0 },
    { kind: "move", x: 10, y: 10 },
    { kind: "line", x: 10, y: 15 },
    { kind: "quad", x1: 10, y1: 15, x: 11, y: 16 },
  ]);
});

test("text the platform lays out becomes a text box at its rectangle or point", () => {
  const font = { families: ["sans-serif"], size: 12 };
  const drawing = convertDrawing(
    [
      fact("androidx.compose.ui.text.TextPainterKt.drawText-d8-rzKo", {
        text: "Hello there",
        rect,
        font,
        paint: red,
        align: "center",
        maxLines: 2,
      }),
      {
        platform: "iOS",
        path: "SwiftUICore.GraphicsContext.draw(_:in:)",
        value: {
          text: "Hi",
          point: { x: 5, y: 6 },
          anchor: { x: 0.5, y: 0.5 },
          font,
        },
      },
    ],
    { width: 60, height: 60 },
  );
  const [box, point] = drawing.commands;
  assert.equal(box.op, "textBox");
  assert.deepEqual([box.x, box.y, box.width, box.height], [10, 20, 40, 20]);
  assert.deepEqual(box.anchor, [0, 0]);
  assert.equal(box.align, "center");
  assert.equal(box.maxLines, 2);
  assert.deepEqual(
    [point.op, point.x, point.y, point.anchor],
    ["textBox", 5, 6, [0.5, 0.5]],
  );
  assert.equal(point.width, undefined);
});

test("paths computed from paths paint from their operands or their computed outline", () => {
  const draw = (path, paint = red, op = `${canvas}.drawPath`) =>
    convertDrawing([fact(op, { path, paint })], { width: 60, height: 60 })
      .commands;
  const a = { segments: [{ op: "addRect", rect }] };
  const b = {
    segments: [
      { op: "addOval", rect: { left: 30, top: 10, right: 70, bottom: 50 } },
    ],
  };
  const ops = (commands) =>
    commands.map((c) => (c.op === "fill" ? `fill:${c.paint.blend}` : c.op));
  // A difference fills the first operand and removes the second in a layer.
  assert.deepEqual(
    ops(draw({ combine: { operation: "difference", first: a, second: b } })),
    [
      "save",
      "beginLayer",
      "fill:source-over",
      "fill:destination-out",
      "endLayer",
      "restore",
    ],
  );
  // The layer carries the paint's alpha; the operands are painted opaque inside it.
  const half = draw(
    { combine: { operation: "intersect", first: a, second: b } },
    { ...red, alpha: 0.5 },
  );
  assert.equal(half[1].opacity, 0.5);
  assert.deepEqual(ops(half).slice(2, 4), [
    "fill:source-over",
    "fill:destination-in",
  ]);
  assert.equal(half[2].paint.opacity, 1);
  // xor is both differences.
  assert.equal(
    ops(draw({ combine: { operation: "xor", first: a, second: b } })).filter(
      (o) => o === "fill:destination-out",
    ).length,
    2,
  );
  // A stroke of a combination is reported; a stroke outline filled is the stroke.
  assert.equal(
    draw(
      { combine: { operation: "union", first: a, second: b } },
      { ...red, style: "stroke" },
    )[0].reason,
    "the stroke of a boolean path combination is not modeled",
  );
  const outline = draw({
    strokeOutline: { path: a, stroke: { strokeWidth: 3, cap: "round" } },
  });
  assert.equal(outline[0].op, "stroke");
  assert.equal(outline[0].stroke.width, 3);
  assert.equal(outline[0].stroke.cap, "round");
  // Reversed and trimmed paths are computed.
  const reversed = draw(
    { reverse: a },
    { ...red, style: "stroke", strokeWidth: 1 },
  )[0];
  assert.deepEqual(reversed.path.segments[0], { kind: "move", x: 10, y: 40 });
  const trimmed = draw(
    { trim: { path: a, from: 0, to: 0.25 } },
    { ...red, style: "stroke", strokeWidth: 1 },
  )[0];
  assert.deepEqual(trimmed.path.segments, [
    { kind: "move", x: 10, y: 20 },
    { kind: "line", x: 40, y: 20 },
  ]);
  // The lines of a path inside another are its stroke clipped to it.
  const lines = draw(
    { lineClip: { path: a, by: b, inside: true } },
    { ...red, style: "stroke", strokeWidth: 1 },
  );
  assert.deepEqual(ops(lines), ["save", "clip", "stroke", "restore"]);
  // A clip to an intersection is two clips; to a union it is reported.
  const clip = (path) =>
    convertDrawing([fact(`${canvas}.clipPath`, { path })], {
      width: 60,
      height: 60,
    }).commands;
  assert.deepEqual(
    ops(clip({ combine: { operation: "intersect", first: a, second: b } })),
    ["clip", "clip"],
  );
  assert.equal(
    clip({ combine: { operation: "union", first: a, second: b } })[0].op,
    "unsupported",
  );
});

test("a trimmed vector path strokes the kept part, past the end from the start", () => {
  const stroke = (trim) =>
    convertDrawing(
      [
        fact(vnode, {
          rect: { left: 0, top: 0, right: 40, bottom: 40 },
          viewport: { width: 40, height: 40 },
          root: {
            children: [
              {
                path: {
                  path: { data: "M0 0H40V40H0Z" },
                  stroke: red,
                  strokeWidth: 2,
                  ...trim,
                },
              },
            ],
          },
        }),
      ],
      { width: 40, height: 40 },
    ).commands.find((command) => command.op === "stroke").path.segments;
  assert.deepEqual(stroke({ trimEnd: 0.25 }), [
    { kind: "move", x: 0, y: 0 },
    { kind: "line", x: 40, y: 0 },
  ]);
  // Shifted by 0.875, the quarter runs over the closing edge into the first one.
  const wrapped = stroke({ trimEnd: 0.25, trimOffset: 0.875 });
  assert.deepEqual(wrapped[0], { kind: "move", x: 0, y: 20 });
  assert.deepEqual(wrapped.at(-1), { kind: "line", x: 20, y: 0 });
});

test("points draw as dots or squares, line pairs or one polyline by their mode", () => {
  const draw = (mode, cap = "butt", strokeWidth = 4) =>
    convertDrawing(
      [
        fact(`${scope}.drawPoints`, {
          mode,
          points: [10, 10, 30, 10, 30, 30],
          paint: { ...red, strokeWidth, cap, style: "stroke" },
        }),
      ],
      { width: 60, height: 60 },
    ).commands;
  const [squares] = draw("points");
  assert.equal(squares.op, "fill");
  assert.deepEqual(squares.path.segments.slice(0, 2), [
    { kind: "move", x: 8, y: 8 },
    { kind: "line", x: 12, y: 8 },
  ]);
  const [dots] = draw("points", "round");
  assert.equal(dots.path.segments.filter((s) => s.kind === "arc").length, 3);
  assert.equal(dots.path.segments[0].rx, 2);
  // Lines take pairs and ignore an odd last point.
  const [lines] = draw("lines");
  assert.equal(lines.op, "stroke");
  assert.deepEqual(lines.path.segments, [
    { kind: "move", x: 10, y: 10 },
    { kind: "line", x: 30, y: 10 },
  ]);
  const [polygon] = draw("polygon");
  assert.equal(polygon.path.segments.length, 3);
  assert.equal(
    draw("points", "butt", 0)[0].reason,
    "a hairline point (width 0) is not modeled",
  );
});

test("a graphics layer replays its facts placed, clipped and composited", () => {
  const commands = convertDrawing(
    [
      fact("androidx.compose.ui.graphics.layer.GraphicsLayerKt.drawLayer", {
        layer: {
          topLeft: { x: 10, y: 20 },
          size: { width: 40, height: 20 },
          alpha: 0.5,
          rotation: 90,
          clip: true,
          facts: [fact(`${scope}.drawRect`, { rect, paint: red })],
        },
      }),
    ],
    { width: 100, height: 60 },
  ).commands;
  assert.deepEqual(
    commands.map((c) => c.op),
    ["save", "transform", "clip", "beginLayer", "fill", "endLayer", "restore"],
  );
  // Rotated a quarter turn about its center (20, 10), placed at (10, 20).
  const [a, b, c, d, e, f] = commands[1].matrix;
  const at = (x, y) => [a * x + c * y + e, b * x + d * y + f];
  assert.deepEqual(at(20, 10).map(Math.round), [30, 30]);
  assert.deepEqual(at(0, 0).map(Math.round), [40, 10]);
  assert.equal(commands[3].opacity, 0.5);
  assert.equal(
    convertDrawing(
      [
        fact("androidx.compose.ui.graphics.layer.GraphicsLayerKt.drawLayer", {
          layer: { rotationX: 30, facts: [] },
        }),
      ],
      { width: 10, height: 10 },
    ).commands[0].reason,
    "a graphics layer rotated about x or y needs a perspective transform",
  );
});

test("a gradient's tile mode or options say how it continues past its ends", () => {
  const shader = (extra) => ({
    kind: "linear",
    from: { x: 0, y: 0 },
    to: { x: 10, y: 0 },
    colors: [
      [255, 0, 0, 255],
      [0, 0, 255, 255],
    ],
    ...extra,
  });
  const first = (extra) =>
    convertDrawing(
      [fact(`${scope}.drawRect`, { rect, paint: { shader: shader(extra) } })],
      {
        width: 100,
        height: 60,
      },
    ).commands[0];
  assert.equal(first({}).paint.source.spread, undefined);
  assert.equal(first({ tileMode: "repeated" }).paint.source.spread, "repeat");
  assert.equal(first({ options: ["mirror"] }).paint.source.spread, "reflect");
  assert.equal(first({ tileMode: "decal" }).paint.source.spread, "decal");
  assert.equal(
    first({ options: ["linearColor"] }).paint.source.colorSpace,
    "srgb-linear",
  );
});

test("a UIKit frame fills a point-wide band inside the rectangle", () => {
  const [frame] = convertDrawing(
    [
      {
        platform: "iOS",
        path: "UIKit.UIRectFrame(_:)",
        value: {
          rect: { left: 10, top: 10, right: 30, bottom: 20 },
          paint: red,
        },
      },
    ],
    { width: 40, height: 30 },
  ).commands;
  assert.equal(frame.op, "fill");
  assert.equal(frame.fillRule, "evenodd");
  assert.deepEqual(
    frame.path.segments.filter((s) => s.kind === "move"),
    [
      { kind: "move", x: 10, y: 10 },
      { kind: "move", x: 11, y: 11 },
    ],
  );
});
