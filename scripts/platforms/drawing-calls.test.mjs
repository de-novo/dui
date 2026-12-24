// The drawing calls of SwiftUI, AppKit and UIKit beside the commands they become: the hosts drew
// both (drawing-measures.mjs calls), and rules/controls/measured/calls-drawing.v1.json has how
// far apart the pictures were.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { CASES, drawings } from "./drawing-calls.mjs";
import { convertDrawing } from "./drawing.mjs";

const { measured } = JSON.parse(readFileSync(new URL("../../rules/controls/measured/calls-drawing.v1.json", import.meta.url), "utf8"));

// SwiftUI smooths slanted edges in its own way, so single pixels of an edge differ while the ink
// is the same, and it draws the soft edge of a shadow by an approximation of the Gaussian.
const OWN_EDGES = /^swiftui (stroke|rotate)/;
const mostApart = (name) => (OWN_EDGES.test(name) ? 60 : name === "swiftui shadow" ? 12 : 2);

test("a drawing call and the commands it becomes make the same picture", () => {
  for (const host of Object.keys(CASES))
    for (const [name, { commands }] of Object.entries(drawings(host))) {
      const { most, ink: [native, ours], commands: drawn } = measured[name];
      assert.deepEqual(JSON.parse(JSON.stringify(commands)), drawn, `${name}: the host has to draw the commands again`);
      assert.ok(!commands.some(({ op }) => op === "unsupported"), name);
      assert.ok(native > 0 && Math.abs(ours / native - 1) < 0.02, `${name}: the ink`);
      assert.ok(most <= mostApart(name), `${name}: ${most}`);
    }
  assert.equal(Object.keys(measured).length, Object.values(CASES).flatMap(Object.keys).length);
});

const RECT = { left: 4, top: 4, right: 20, bottom: 12 };
const drawn = (path, value) => convertDrawing([{ platform: "Compose", path: `androidx.compose.ui.graphics.${path}`, value }], { width: 40, height: 20 }).commands;
const punched = (blend, paint) => drawn("Canvas.drawRect", { rect: RECT, paint: { color: "#ff0000", blend, ...paint } });

test("an operator reaches no further than the shape", () => {
  assert.deepEqual(punched("clear").map(({ op, paint }) => [op, paint.source.color, paint.blend]), [["fill", "#000000ff", "destination-out"]]);
  assert.deepEqual(punched("copy", { alpha: 0.5 }).map(({ paint }) => [paint.opacity, paint.blend]), [[1, "destination-out"], [0.5, "lighter"]]);
  assert.deepEqual(punched("copy").map(({ paint }) => paint.blend), ["source-over"], "an opaque color covers what was there");
  for (const blend of ["source-in", "modulate"]) {
    const commands = punched(blend);
    assert.deepEqual(commands.map(({ op }) => op), ["save", "clip", "fill", "restore"], blend);
    assert.equal(commands[2].paint.blend, blend);
  }
  assert.match(punched("source-in", { style: "stroke", strokeWidth: 2 })[0].reason, /the blend source-in of a stroke is not modeled/);
  assert.deepEqual(punched("multiply").map(({ op }) => op), ["fill"], "what changes nothing outside stays one command");
});
