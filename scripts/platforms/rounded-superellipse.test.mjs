import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertDrawing } from "./drawing.mjs";
import { cornerRadii, roundRectSegments } from "../../adapters/native-map/drawn-shapes.mjs";
import { superellipseSegments } from "../../adapters/native-map/rounded-superellipse.mjs";

const { measured } = JSON.parse(
  readFileSync(
    new URL(
      "../../rules/controls/measured/flutter-drawing.v1.json",
      import.meta.url,
    ),
    "utf8",
  ),
);

/** Points of the outline, close enough together to be read as straight lines. */
function flattened(segments) {
  const points = [];
  let pen;
  for (const s of segments.filter(({ kind }) => kind !== "close")) {
    const steps = s.kind === "cubic" ? 32 : s.kind === "line" ? 1 : 0;
    const along = (a, b, c, d, t) =>
      (1 - t) ** 3 * a +
      3 * (1 - t) ** 2 * t * b +
      3 * (1 - t) * t * t * c +
      t ** 3 * d;
    for (let step = 1; step <= steps; step += 1) {
      const t = step / steps;
      points.push(
        s.kind === "line"
          ? [s.x, s.y]
          : [
              along(pen.x, s.x1, s.x2, s.x, t),
              along(pen.y, s.y1, s.y2, s.y, t),
            ],
      );
    }
    if (s.kind === "move") points.push([s.x, s.y]);
    pen = s;
  }
  return points;
}

function distance([x, y], [ax, ay], [bx, by]) {
  const [dx, dy] = [bx - ax, by - ay];
  const length = dx * dx + dy * dy;
  const t =
    length &&
    Math.min(1, Math.max(0, ((x - ax) * dx + (y - ay) * dy) / length));
  return Math.hypot(x - ax - t * dx, y - ay - t * dy);
}

test("a rounded superellipse follows every outline measured in Flutter", () => {
  assert.equal(measured.superellipses.length, 21);
  for (const { width, height, radii, points } of measured.superellipses) {
    const rect = { left: 0, top: 0, right: width, bottom: height };
    const corners = cornerRadii(rect, {
      radii: radii.map(([x, y]) => ({ x, y })),
    });
    const outline = flattened(superellipseSegments(rect, corners));
    for (const at of points) {
      const off = Math.min(
        ...outline.map((from, index) =>
          distance(at, from, outline[(index + 1) % outline.length]),
        ),
      );
      // The radii are 100: a quarter of a percent of them.
      assert.ok(off <= 0.25, `${width} × ${height}: ${off} at ${at}`);
    }
  }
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

test("corners of different sizes keep their own, and shrink together when they do not fit", () => {
  const rect = { left: 0, top: 0, right: 40, bottom: 20 };
  const radii = [30, 20, 0, 10].map((r) => ({ x: r, y: r }));
  assert.deepEqual(
    cornerRadii(rect, { radii }).map(({ x }) => x),
    [15, 10, 0, 5],
  );
  const segments = roundRectSegments(rect, cornerRadii(rect, { radii }));
  assert.deepEqual(
    segments.map(({ kind }) => kind),
    ["move", "arc", "line", "arc", "arc", "close"],
  );
  assert.deepEqual([segments[1].cx, segments[1].cy], [30, 10]);
  assert.deepEqual([segments[3].cx, segments[3].cy], [5, 15]);
});
