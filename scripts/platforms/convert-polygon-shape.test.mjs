// Compose `PolygonShape` values convert where the API reference fixes their outline.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { sdkTheme } from "../../adapters/native-map/inputs.mts";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";

const from = {
  syntax: "inline",
  text: "test",
  location: { file: "test", line: 1, column: 1, start: 0, end: 4 },
};
const S = "androidx.compose.foundation.shape.";
const api = (path, args) => ({ api: S + path, ...(args ? { args } : {}) });
const dp = (value) => ({ value, unit: "dp" });
const clipped = (shape, direction = "ltr", size) =>
  convertElement(
    [
      {
        platform: "Compose",
        path: "androidx.compose.ui.draw.ClipKt.clip",
        value: { shape },
        from,
        direction,
        ...(size ? { size } : {}),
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
  // Two arcs that together are longer than the side share it.
  assert.deepEqual(corners(polygonClip({ rounding: rounding(11) })).slice(0, 3), [["move", 0, 10], ["cubic", 10, 0], ["line", 30, 0]]);
  // A list for other vertices stays open.
  assert.equal(polygonClip({ perVertexRounding: { value: [rounding(4)] } }), undefined);
  assert.equal(polygonClip({ rounding: rounding(4, 0.5) }), undefined);
});

// ---- The outlines of the library itself, fixtures/compose-polygons.json ----

const { polygons } = JSON.parse(readFileSync(new URL("../../fixtures/compose-polygons.json", import.meta.url), "utf8"));
const share = (value, smoothing) => api("CornerRounding.Companion.fraction", { fraction: { value }, ...(smoothing ? { smoothing: { value: smoothing } } : {}) });
const call = (name, args) => api(`PolygonShape.Companion.${name}`, Object.fromEntries(Object.entries(args).map(([key, value]) => [key, typeof value === "number" ? { value } : value])));
const step = (name, args = {}) => api(`PolygonShapeTransformScope.${name}`, args);
const changed = (shape, ...block) => api("PolygonShape.transform", { receiver: shape, block: { value: block } });
const five = call("regularPolygon", { numVertices: 5 });
const star = call("star", { numPoints: 5, innerRadiusRatio: 0.6, outerRounding: share(0.2) });
const material = (name, startAngle) => ({ api: "androidx.compose.material3.MaterialShapesKt.toShape", args: { receiver: { api: `androidx.compose.material3.MaterialShapes.Companion.${name}` }, ...(startAngle ? { startAngle: { value: startAngle } } : {}) } });
const both = (value) => ({ value: { x: value[0], y: value[1] } });
const SHAPES = {
  circle: call("circle", {}),
  "regularPolygon 5": five,
  "regularPolygon 6 fraction 0.2": call("regularPolygon", { numVertices: 6, rounding: share(0.2) }),
  "regularPolygon 3 dp 8": call("regularPolygon", { numVertices: 3, rounding: rounding(8) }),
  "regularPolygon 4 dp 200": call("regularPolygon", { numVertices: 4, rounding: rounding(200) }),
  "star 5": call("star", { numPoints: 5 }),
  "star 5 0.6 fraction 0.2": star,
  "star 8 0.8 fraction 0.2 dp 4": call("star", { numPoints: 8, innerRadiusRatio: 0.8, outerRounding: share(0.2), innerRounding: rounding(4) }),
  "pillStar 6": call("pillStar", { numPoints: 6 }),
  "pillStar 8 0.7 0.5 0 fraction 0.1": call("pillStar", { numPoints: 8, innerRadiusRatio: 0.7, outerRounding: share(0.1) }),
  "pillStar 5 0.5 0.2 0.05": call("pillStar", { numPoints: 5, vertexSpacing: 0.2, startLocation: 0.05 }),
  "regularPolygon 5 translate then scale": changed(five, step("translate", { x: { value: 10 }, y: { value: 0 } }), step("scale", { scaleX: { value: 0.5 }, scaleY: { value: 0.5 } })),
  "regularPolygon 5 rotate 30": changed(five, step("rotate", { degrees: { value: 30 } })),
  "regularPolygon 5 scale 0.5 2": changed(five, step("scale", { scaleX: { value: 0.5 }, scaleY: { value: 2 } })),
  "regularPolygon 5 scale 0.5 0.5 pivot 10 20": changed(five, step("scale", { scaleX: { value: 0.5 }, scaleY: { value: 0.5 }, pivot: both([10, 20]) })),
  "regularPolygon 5 scaleToFit": changed(five, step("scaleToFit")),
  "regularPolygon 5 scaleToFit Crop TopStart": changed(five, step("scaleToFit", { contentScale: { api: "androidx.compose.ui.layout.ContentScale.Companion.Crop" }, alignment: { api: "androidx.compose.ui.Alignment.Companion.TopStart" } })),
  "regularPolygon 5 scaleToFit FillBounds": changed(five, step("scaleToFit", { contentScale: { api: "androidx.compose.ui.layout.ContentScale.Companion.FillBounds" } })),
  "star 5 0.6 fraction 0.2 scaleToFit": changed(star, step("scaleToFit")),
  "Arrow toShape": material("Arrow"),
  "Arrow toShape 90": material("Arrow", 90),
  "Arrow toShape 30": material("Arrow", 30),
  "Heart toShape 200": material("Heart", 200),
};

// Points along an outline of [x1, y1, x2, y2, x, y] curves and [x, y] lines.
function along(segments) {
  const points = [];
  let [x, y] = [0, 0];
  for (const numbers of segments) {
    const end = numbers.slice(-2);
    const [x1, y1, x2, y2] = numbers.length === 6 ? numbers : [x, y, ...end];
    for (let t = 0; t <= 1 && points.length; t += 1 / 64) {
      const [a, b, c, d] = [(1 - t) ** 3, 3 * (1 - t) ** 2 * t, 3 * (1 - t) * t * t, t ** 3];
      points.push([a * x + b * x1 + c * x2 + d * end[0], a * y + b * y1 + c * y2 + d * end[1]]);
    }
    if (!points.length) points.push(end);
    [x, y] = end;
  }
  return points;
}

// How far the points of one outline lie from the other at most.
const apart = (one, other) => Math.max(...one.map(([x, y]) => {
  let nearest = Infinity;
  other.forEach(([ax, ay], at) => {
    const [bx, by] = other[(at + 1) % other.length];
    const [dx, dy] = [bx - ax, by - ay];
    const t = Math.max(0, Math.min(1, ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy || 1)));
    nearest = Math.min(nearest, Math.hypot(ax + t * dx - x, ay + t * dy - y));
  });
  return nearest;
}));

function ownPath(shape, { width, height }) {
  if (shape.circle) return Array.from({ length: 720 }, (_, at) => [width / 2 + (Math.min(width, height) / 2) * Math.cos((at * Math.PI) / 360), height / 2 + (Math.min(width, height) / 2) * Math.sin((at * Math.PI) / 360)]);
  const across = ({ value, unit }, side) => (unit === "percent" ? (value * side) / 100 : value);
  const names = [["x1", "y1"], ["x2", "y2"], ["x", "y"]];
  return along(shape.boxPath.segments.filter(({ kind }) => kind !== "close").map((segment) => names.filter(([x]) => segment[x]).flatMap(([x, y]) => [across(segment[x], width), across(segment[y], height)])));
}

for (const [name, shape] of Object.entries(SHAPES))
  test(`the outline of ${name} is that of the library`, () => {
    for (const [box, path] of Object.entries(polygons[name])) {
      const [width, height] = box.split("x").map(Number);
      const result = clipped(shape, "ltr", { width, height });
      const own = ownPath(clip(result)?.clips[0].shape ?? assert.fail(reasons(result).join()), { width, height });
      const library = along(path.filter((segment) => segment.length > 2).map((segment) => segment.slice(segment[0] === "Cubic" ? -6 : -2)));
      assert.ok(apart(own, library) < 0.05 && apart(library, own) < 0.05, `${box}: ${apart(own, library)} and ${apart(library, own)}`);
    }
  });

test("a polygon in the smaller side needs the laid-out size", () => {
  assert.equal(clip(clipped(five)), undefined);
  assert.match(reasons(clipped(five))[0], /the laid-out size/);
});

test("the background and the border of a named shape follow its outline", () => {
  const style = (path, value, size) => {
    const result = convertElement([{ platform: "Compose", path, value, from, direction: "ltr", ...(size ? { size } : {}) }], undefined, { values: sdkTheme("Compose", "light") });
    assert.deepEqual(result.unresolvedStyle, []);
    return result.style;
  };
  const color = { value: [1, 2, 3, 255] };
  const background = style("androidx.compose.foundation.BackgroundKt.background", { color, shape: material("Heart") });
  assert.deepEqual(background.map(({ property }) => property).sort(), ["background", "boxShape"]);
  assert.equal(background.find(({ property }) => property === "boxShape").value.clips[0].shape.boxPath.segments.length, 14);
  const rounded = style("androidx.compose.foundation.BackgroundKt.background", { color, shape: { value: "CircleShape" } });
  assert.ok(rounded.every(({ property }) => property !== "boxShape"));
});
