// How a tile of a CATiledLayer comes in, against what tile-fade.mjs recorded.
import assert from "node:assert/strict";
import test from "node:test";
import { convertMotion } from "./convert-motion.mjs";
import { path, read } from "./motion-host.mjs";

const from = { syntax: "call", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
const { rows } = read(path("fixtures/native-motion/tile-fade.json"));

/** The straight line through points: where it starts, and how long it takes for 1. */
function lineOf(points) {
  const mean = (axis) => points.reduce((sum, point) => sum + point[axis], 0) / points.length;
  const [x, y] = [mean(0), mean(1)];
  const slope = points.reduce((sum, [u, v]) => sum + (u - x) * (v - y), 0) / points.reduce((sum, [u]) => sum + (u - x) ** 2, 0);
  return { start: x - y / slope, length: 1 / slope };
}

test("a tile fades in evenly for as long as the model says", () => {
  for (const { name, fadeDuration, at } of rows) {
    const { animations } = convertMotion([{ from, platform: "iOS", motion: "widget", type: "CATiledLayer.fadeDuration", arguments: fadeDuration ? { fadeDuration } : {} }], { target: "card" });
    const [{ trigger, timing, tracks }] = animations;
    assert.deepEqual(trigger, { kind: "presence", phase: "enter" });
    assert.deepEqual(tracks, [{ property: "opacity", keyframes: [{ offset: 0, value: { kind: "number", value: 0 } }, { offset: 1 }] }]);
    const { start, length } = lineOf(at.filter(([, share]) => share > 0 && share < 1));
    assert.ok(Math.abs(length * 1000 - timing.durationMs) < 5, `${name}: ${length} s`);
    for (const [seconds, share] of at.slice(1)) {
      const expected = Math.min(1, (seconds - start) / length);
      assert.ok(Math.abs(share - expected) < 0.05, `${name} at ${seconds}: ${share}, not ${expected}`);
    }
  }
});
