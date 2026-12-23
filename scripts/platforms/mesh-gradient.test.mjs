import assert from "node:assert/strict";
import test from "node:test";
import { convertDrawing } from "./drawing.mjs";

const grays = [0, 26, 102, 255];
const columns = [0, 10, 20, 40];
const mesh = (more = {}) => ({
  kind: "mesh",
  width: 4,
  height: 2,
  points: [0, 40].flatMap((y) => columns.map((x) => ({ x, y }))),
  colors: [...grays, ...grays].map((value) => [value, value, value, 255]),
  ...more,
});
const draw = (shader) =>
  convertDrawing(
    [
      {
        platform: "Compose",
        path: "androidx.compose.ui.graphics.Canvas.drawRect",
        value: {
          rect: { left: 0, top: 0, right: 40, bottom: 40 },
          paint: { shader, alpha: 0.5 },
        },
      },
    ],
    { width: 40, height: 40 },
  ).commands;
const at = (stops, offset) => {
  const next = stops.findIndex((stop) => stop.offset >= offset);
  const [a, b] = [stops[Math.max(0, next - 1)], stops[Math.max(1, next)]];
  const red = ({ color }) => parseInt(color.slice(1, 3), 16);
  return (
    red(a) + ((offset - a.offset) / (b.offset - a.offset)) * (red(b) - red(a))
  );
};
const stops = (commands) =>
  commands.find(({ op }) => op === "fill").paint.source.stops;

test("the colors of a mesh run linearly, or along cubics when they are smoothed", () => {
  const straight = draw(mesh({ smoothsColors: false }));
  assert.deepEqual(
    [straight[0].opacity, straight.at(-1).op],
    [0.5, "endLayer"],
  );
  assert.equal(stops(straight).length, 4);
  assert.equal(at(stops(straight), 15 / 40), 64);
  // What SwiftUI drew at 5, 12, 25 and 34 of 40 (the pixels' centers) for these grays.
  const smooth = stops(draw(mesh()));
  const slopes = [0, 51, 114.5, 0];
  const cubic = (cell, t) => {
    const [a, b] = [grays[cell], grays[cell + 1]];
    const rise = t * t * (3 - 2 * t);
    return (
      a +
      rise * (b - a) +
      t * (1 - t) ** 2 * slopes[cell] -
      t * t * (1 - t) * slopes[cell + 1]
    );
  };
  for (const [x, cell, t] of [
    [5, 0, 0.5],
    [12.5, 1, 0.25],
    [25, 2, 0.25],
    [35, 2, 0.75],
  ])
    assert.ok(Math.abs(at(smooth, x / 40) - cubic(cell, t)) <= 1, `${x}`);
});

test("a mesh with bent rows is reported", () => {
  const points = mesh().points.map((point) => ({ ...point }));
  points[1].y = 5;
  assert.match(draw(mesh({ points }))[0].reason, /bent/);
});
