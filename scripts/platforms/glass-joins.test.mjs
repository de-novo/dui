import assert from "node:assert/strict";
import { test } from "node:test";
import { distance, joined, recorded } from "./glass-joins.mjs";

/** SwiftUI's own spacing, which it uses for a container without one. */
const USUAL = 8;
const { cases } = recorded();

/** How far the measured outline lies from the one of the rule, in points. */
function misses({ pieces: [first, second], spacing = USUAL, outline }) {
  return outline.map((point) => Math.abs(joined(distance(first, point), distance(second, point), spacing)));
}

test("close pieces of glass join by one rule in UIKit and SwiftUI", () => {
  for (const one of cases.filter(({ union }) => !union)) {
    const found = misses(one);
    assert.ok(found.length > 40, one.name);
    // Beside a sharp corner the direction turns within a point, and up to half a point is missed.
    assert.ok(Math.max(...found) < 0.5, `${one.name}: ${Math.max(...found)}`);
    assert.ok(found.filter((miss) => miss > 0.13).length <= 2, one.name);
  }
});

test("a union is one piece in the box around its members", () => {
  const [{ pieces, outline }] = cases.filter(({ union }) => union);
  const edges = (at, size) => [Math.min(...pieces.map((one) => one[at])), Math.max(...pieces.map((one) => one[at] + one[size]))];
  const [[left, right], [top, bottom]] = [edges(0, 2), edges(1, 3)];
  const whole = [left, top, right - left, bottom - top, pieces[0][4]];
  for (const point of outline) assert.ok(Math.abs(distance(whole, point).value) < 0.3, `${point}`);
});
