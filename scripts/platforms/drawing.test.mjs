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
    "color",
    "text",
    "image",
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
      fact(`${canvas}.drawPoints`, {}),
      fact(`${canvas}.clipRect`, { rect, op: "difference" }),
      fact(`${scope}.drawPath`, {
        path: { segments: [{ op: "conicTo" }] },
        paint: red,
      }),
      fact(`${scope}.drawRoundRect`, {
        rect,
        radii: [
          { x: 1, y: 1 },
          { x: 2, y: 2 },
        ],
        paint: red,
      }),
    ],
    { width: 100, height: 60 },
  ).commands;
  assert.deepEqual(
    commands.map((command) => [command.op, command.name]),
    [
      ["unsupported", `${canvas}.drawPoints`],
      ["unsupported", "clipRect"],
      ["unsupported", "path"],
      ["unsupported", "roundRect"],
    ],
  );
});
