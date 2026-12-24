import assert from "node:assert/strict";
import test from "node:test";
import { projection } from "./uikit-look/wheels.mjs";

const seen = ({ a, b, c, d, e, f, g, h }, x, y) => [(a * x + c * y + e) / (g * x + h * y + 1), (b * x + d * y + f) / (g * x + h * y + 1)];

test("a projection sends the corners of a row where the host saw them", () => {
  const corners = [[45, 18.6], [166, 18.6], [166.2, 23.1], [41.3, 23.1]];
  const found = projection({ left: 33.65, width: 133, height: 32 }, corners);
  [[33.65, 0], [166.65, 0], [166.65, 32], [33.65, 32]].forEach(([x, y], at) => {
    const [u, v] = seen(found, x, y);
    assert.ok(Math.hypot(u - corners[at][0], v - corners[at][1]) < 1e-9);
  });
});

test("corners on one line are no projection", () => {
  assert.throws(() => projection({ left: 0, width: 10, height: 10 }, [[0, 5], [0, 5], [0, 5], [0, 5]]), /one line/);
});
