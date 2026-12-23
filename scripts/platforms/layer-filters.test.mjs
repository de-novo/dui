import assert from "node:assert/strict";
import test from "node:test";
import { convertDrawing } from "./drawing.mjs";
import {
  colorFilter,
  effectFilters,
  layerFilters,
  placeFilters,
} from "./layer-filters.mjs";

const scope = "androidx.compose.ui.graphics.drawscope.DrawScope";
const canvas = "androidx.compose.ui.graphics.Canvas";
const fact = (path, value) => ({ platform: "Compose", path, value });
const rect = { left: 10, top: 20, right: 50, bottom: 40 };
const red = { color: [255, 0, 0, 255] };

test("effects become filters, the inner one of a chain first", () => {
  assert.deepEqual(
    effectFilters({
      kind: "chain",
      outer: { kind: "offset", x: 2, y: 3 },
      inner: { kind: "blur", sigmaX: 4, sigmaY: 1, tileMode: "decal" },
    }),
    [
      { kind: "blur", stdDeviationX: 4, stdDeviationY: 1 },
      { kind: "offset", dx: 2, dy: 3 },
    ],
  );
  assert.match(effectFilters({ kind: "blur", sigmaX: 4 }), /edge mode/);
});

test("a blur radius is measured, and its layer goes on past the edges by default", () => {
  const blur = { kind: "blur", radiusX: 8, radiusY: 0 };
  const layer = (filters) => ({
    op: "beginLayer",
    opacity: 1,
    blend: "source-over",
    localFilters: filters,
  });
  const size = { width: 40, height: 20 };
  const place = (area) => placeFilters([layer(effectFilters(blur, area))], size);
  const [whole] = place(size);
  assert.equal(whole.filters[0].past, "pad");
  assert.ok(Math.abs(whole.filters[0].stdDeviationX - 5.1188) < 1e-9);
  assert.equal(whole.filters[0].stdDeviationY, 0);
  assert.deepEqual(Object.keys(whole.filters[0]).sort(), [
    "kind",
    "past",
    "stdDeviationX",
    "stdDeviationY",
  ]);
  assert.match(place({ width: 20, height: 20 })[0].reason, /edges/);
  const decal = effectFilters({ ...blur, tileMode: "decal" });
  assert.equal(decal[0].past, undefined);
});

test("a color matrix's offsets move from 0..255 into 0..1", () => {
  const values = Array.from({ length: 20 }, (_, at) => (at % 5 === 4 ? 51 : 1));
  const { values: out } = colorFilter({ kind: "matrix", values });
  assert.equal(out[4], 0.2);
  assert.equal(out[0], 1);
  assert.match(colorFilter({ kind: "tint" }), /not modeled/);
  assert.deepEqual(layerFilters({}), []);
});

test("filters move into the drawing's space by the transform of their layer", () => {
  const begin = (localFilters) => ({
    op: "beginLayer",
    opacity: 1,
    blend: "source-over",
    localFilters,
  });
  const quarter = { op: "transform", matrix: [0, 2, -2, 0, 5, 5] };
  const out = placeFilters([
    { op: "save" },
    quarter,
    begin([
      { kind: "offset", dx: 3, dy: 0 },
      { kind: "blur", stdDeviationX: 4, stdDeviationY: 1 },
    ]),
    { op: "endLayer" },
    { op: "restore" },
    begin([{ kind: "offset", dx: 3, dy: 0 }]),
    { op: "endLayer" },
  ]);
  assert.deepEqual(out[2].filters, [
    { kind: "offset", dx: 0, dy: 6 },
    { kind: "blur", stdDeviationX: 2, stdDeviationY: 8 },
  ]);
  assert.equal(out[2].localFilters, undefined);
  // After the restore the transform is the drawing's own again.
  assert.deepEqual(out[5].filters, [{ kind: "offset", dx: 3, dy: 0 }]);
  const turn = Math.SQRT1_2;
  const turned = placeFilters([
    { op: "transform", matrix: [turn, turn, -turn, turn, 0, 0] },
    begin([{ kind: "blur", stdDeviationX: 2, stdDeviationY: 2 }]),
    begin([{ kind: "blur", stdDeviationX: 2, stdDeviationY: 1 }]),
  ]);
  assert.ok(Math.abs(turned[1].filters[0].stdDeviationX - 2) < 1e-9);
  assert.equal(turned[2].op, "unsupported");
  assert.equal(turned[3].filters, undefined);
});

test("a graphics layer's render effect and color filter filter the layer", () => {
  const drawing = convertDrawing(
    [
      fact("androidx.compose.ui.graphics.layer.GraphicsLayerKt.drawLayer", {
        layer: {
          size: { width: 40, height: 20 },
          rotation: 90,
          renderEffect: { kind: "offset", x: 5, y: 0 },
          colorFilter: {
            kind: "matrix",
            values: Array.from({ length: 20 }, () => 0),
          },
          facts: [fact(`${scope}.drawRect`, { rect, paint: red })],
        },
      }),
    ],
    { width: 100, height: 60 },
  );
  const layer = drawing.commands.find((c) => c.op === "beginLayer");
  // A quarter turn moves the layer's x axis onto the drawing's y axis.
  const [offset, matrix] = layer.filters;
  assert.ok(Math.abs(offset.dx) < 1e-9 && Math.abs(offset.dy - 5) < 1e-9);
  assert.equal(matrix.kind, "colorMatrix");
});

test("a saveLayer's paint filters its layer, and a paint's mask filter blurs its shape", () => {
  const { commands } = convertDrawing(
    [
      fact(`${canvas}.saveLayer`, {
        alpha: 1,
        imageFilter: { kind: "blur", sigmaX: 2, sigmaY: 2, tileMode: "decal" },
      }),
      fact(`${canvas}.restore`, {}),
      fact(`${scope}.drawRect`, {
        rect,
        paint: {
          ...red,
          maskFilter: { kind: "blur", style: "outer", sigma: 3 },
        },
      }),
    ],
    { width: 100, height: 60 },
  );
  assert.deepEqual(commands[1].filters, [
    { kind: "blur", stdDeviationX: 2, stdDeviationY: 2 },
  ]);
  assert.deepEqual(
    commands.slice(4).map((c) => c.op + (c.paint ? `:${c.paint.blend}` : "")),
    [
      "beginLayer",
      "beginLayer",
      "fill:source-over",
      "endLayer",
      "fill:destination-out",
      "endLayer",
    ],
  );
  assert.deepEqual(commands[5].filters, [
    { kind: "blur", stdDeviationX: 3, stdDeviationY: 3 },
  ]);
});
