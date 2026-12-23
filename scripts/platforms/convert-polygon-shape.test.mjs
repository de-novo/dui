// Compose `PolygonShape` values convert where the API reference fixes their outline.
import assert from "node:assert/strict";
import test from "node:test";
import { sdkTheme } from "../../adapters/native-map/named-values.mjs";
import { convertElement } from "./convert.mjs";

const from = {
  syntax: "inline",
  text: "test",
  location: { file: "test", line: 1, column: 1, start: 0, end: 4 },
};
const S = "androidx.compose.foundation.shape.";
const api = (path, args) => ({ api: S + path, ...(args ? { args } : {}) });
const dp = (value) => ({ value, unit: "dp" });
const clipped = (shape, direction = "ltr") =>
  convertElement(
    [
      {
        platform: "Compose",
        path: "androidx.compose.ui.draw.ClipKt.clip",
        value: { shape },
        from,
        direction,
      },
    ],
    undefined,
    { values: sdkTheme("Compose", "light") },
  );
const clip = (result) => result.style.findLast((item) => item.property === "clipShape")?.value;
const reasons = (result) => result.unresolvedStyle.map((item) => item.reason);
const round = (corners) => ({
  kind: "clipShape",
  clips: [
    {
      shape: {
        inset: {
          top: dp(0),
          right: dp(0),
          bottom: dp(0),
          left: dp(0),
          round: Object.fromEntries(
            Object.entries(corners).map(([name, r]) => [name, { x: r, y: r }]),
          ),
        },
      },
    },
  ],
});
const rounding = (radius, smoothing) =>
  api("CornerRounding.Companion.dp", {
    radius: dp(radius),
    ...(smoothing ? { smoothing: { value: smoothing } } : {}),
  });
const unrounded = api("CornerRounding.Companion.Unrounded");

test("a PolygonShape rectangle rounds its corners with circular arcs", () => {
  // `rectangle(rounding)` fills the bounds with one rounding on every corner.
  assert.deepEqual(
    clip(clipped(api("PolygonShape.Companion.rectangle", { rounding: rounding(8) }))),
    round({
      topLeft: dp(8),
      topRight: dp(8),
      bottomRight: dp(8),
      bottomLeft: dp(8),
    }),
  );
  // Start and end corners mirror in a right-to-left layout; unnamed corners are unrounded.
  const start = api("PolygonShape.Companion.rectangle", {
    topStartRounding: rounding(12),
  });
  assert.deepEqual(
    clip(clipped(start, "rtl")),
    round({
      topLeft: dp(0),
      topRight: dp(12),
      bottomRight: dp(0),
      bottomLeft: dp(0),
    }),
  );
  // Absolute corners do not mirror.
  const left = api("PolygonShape.Companion.absoluteRectangle", {
    topLeftRounding: rounding(6),
  });
  assert.deepEqual(
    clip(clipped(left, "rtl")),
    round({
      topLeft: dp(6),
      topRight: dp(0),
      bottomRight: dp(0),
      bottomLeft: dp(0),
    }),
  );
  // Unrounded corners only clip to the bounds.
  assert.deepEqual(
    clip(clipped(api("PolygonShape.Companion.rectangle", { rounding: unrounded }))),
    round({
      topLeft: dp(0),
      topRight: dp(0),
      bottomRight: dp(0),
      bottomLeft: dp(0),
    }),
  );
});

test("a PolygonShape pill rounds the shorter sides completely", () => {
  const full = { value: 9999, unit: "dp" };
  assert.deepEqual(
    clip(clipped(api("PolygonShape.Companion.pill"))),
    round({
      topLeft: full,
      topRight: full,
      bottomRight: full,
      bottomLeft: full,
    }),
  );
});

test("literal polygon vertices clip in layout pixels", () => {
  const px = (value) => ({ value, unit: "px" });
  const vertices = {
    value: [
      { x: 0, y: 0 },
      { x: 40, y: 0 },
      { x: 20, y: 30 },
    ],
  };
  const shape = api("PolygonShapeKt.PolygonShape", {
    builder: api("PolygonShapeScope.polygon", { vertices }),
  });
  assert.deepEqual(clip(clipped(shape)), {
    kind: "clipShape",
    clips: [
      {
        shape: {
          polygon: {
            points: [
              { x: px(0), y: px(0) },
              { x: px(40), y: px(0) },
              { x: px(20), y: px(30) },
            ],
          },
        },
      },
    ],
  });
});

test("smoothed polygon corners stay unresolved", () => {
  // Smoothing adds Bézier flanking curves that no model shape holds.
  const smooth = clipped(api("PolygonShape.Companion.rectangle", { rounding: rounding(8, 0.5) }));
  assert.equal(clip(smooth), undefined);
  assert.equal(reasons(smooth).length, 1);
  const pill = clipped(api("PolygonShape.Companion.pill", { smoothing: { value: 0.3 } }));
  assert.equal(clip(pill), undefined);
});

const square = { value: [[0, 0], [40, 0], [40, 20], [0, 20]].map(([x, y]) => ({ x, y })) };
const polygonClip = (args) =>
  clip(clipped(api("PolygonShapeKt.PolygonShape", { builder: api("PolygonShapeScope.polygon", { vertices: square, ...args }) })));
const corners = (value) =>
  value.clips[0].shape.path.segments.map(({ kind, x, y }) => [kind, ...(kind === "close" ? [] : [x, y].map((n) => Number(n.toFixed(3)) + 0))]);

test("round polygon vertices are arcs that touch both sides", () => {
  assert.deepEqual(corners(polygonClip({ rounding: rounding(4) })), [
    ["move", 0, 4], ["cubic", 4, 0], ["line", 36, 0], ["cubic", 40, 4], ["line", 40, 16], ["cubic", 36, 20],
    ["line", 4, 20], ["cubic", 0, 16], ["close"],
  ]);
  const own = { value: [rounding(4), unrounded, unrounded, rounding(16)] };
  assert.deepEqual(corners(polygonClip({ perVertexRounding: own })).slice(0, 3), [["move", 0, 4], ["cubic", 4, 0], ["line", 40, 0]]);
  // Two arcs that together are longer than the side, and a list for other vertices, stay open.
  assert.equal(polygonClip({ rounding: rounding(11) }), undefined);
  assert.equal(polygonClip({ perVertexRounding: { value: [rounding(4)] } }), undefined);
  assert.equal(polygonClip({ rounding: rounding(4, 0.5) }), undefined);
});
