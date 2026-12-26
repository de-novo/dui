import assert from "node:assert/strict";

import { marks } from "../picture-diff.mjs";
import type { Picture } from "../pixels.mts";
import type { Rect } from "./source.mts";

type Report = {
  error?: string;
  open: unknown[];
  unrenderable: unknown[];
  unresolved: unknown[];
  boxes: { id: string; x: number; y: number; width: number; height: number }[];
};

export function checkReport(report: Report, boxes: Record<string, Rect>) {
  assert.equal(report.error, undefined);
  for (const issues of [report.open, report.unrenderable, report.unresolved])
    assert.deepEqual(issues, []);
  const remaining = new Set(Object.keys(boxes));
  for (const { id, x, y, width, height } of report.boxes) {
    assert.ok(remaining.delete(id), "unexpected or duplicate box " + id);
    assert.deepEqual([x, y, width, height], boxes[id], id);
  }
  assert.equal(remaining.size, 0, "missing boxes");
}

function rgba(image: Picture, width: number, height: number) {
  assert.equal(image.width, width);
  assert.equal(image.height, height);
  assert.equal(image.channels, 4);
  assert.equal(image.pixels.length, width * height * 4);
  return image.pixels;
}

function difference(a: Uint8Array, b: Uint8Array, at: number) {
  if (a[at + 3] !== b[at + 3]) throw new Error("alpha differs at pixel " + at / 4);
  return Math.max(
    Math.abs(a[at] - b[at]),
    Math.abs(a[at + 1] - b[at + 1]),
    Math.abs(a[at + 2] - b[at + 2]),
  );
}

// A full-window comparison with no ignored edges, text or margin. Flutter's
// omitted scene differs in all thirteen tiles. Only use it inside the tile
// whose declaration was removed; every other GPUI pixel must stay identical.
export function compareScene(
  host: Picture,
  omitted: Picture,
  drawn: Picture,
  screen: Rect,
  scale: number,
) {
  const width = screen[2] * scale;
  const height = screen[3] * scale;
  const reference = rgba(host, width, height);
  const control = rgba(omitted, width, height);
  const base = rgba(drawn, width, height);
  let maxRGB = 0;
  for (let at = 0; at < base.length; at += 4) {
    maxRGB = Math.max(maxRGB, difference(reference, base, at));
  }
  assert.ok(maxRGB <= 2, "full GPUI scene differs from Flutter by " + maxRGB);

  return (without: Picture, tile: Rect) => {
    const result = rgba(without, width, height);
    const [x, y, w, h] = tile.map((n) => n * scale);
    assert.ok(
      [x, y, w, h].every(Number.isInteger) &&
        w > 0 &&
        h > 0 &&
        x >= 0 &&
        y >= 0 &&
        x + w <= width &&
        y + h <= height,
    );
    let changed = 0;
    let controlMaxRGB = 0;
    for (let at = 0; at < base.length; at += 4) {
      const px = (at / 4) % width;
      const py = Math.floor(at / 4 / width);
      const effect = difference(base, result, at) !== 0;
      if (px < x || px >= x + w || py < y || py >= y + h) {
        if (effect) throw new Error("omission changed a different region at pixel " + at / 4);
        continue;
      }
      if (effect !== (difference(reference, control, at) !== 0)) {
        throw new Error("omission changed different pixels than Flutter at pixel " + at / 4);
      }
      if (effect) changed++;
      controlMaxRGB = Math.max(controlMaxRGB, difference(control, result, at));
    }
    assert.ok(controlMaxRGB <= 2, "omitted layer differs from Flutter by " + controlMaxRGB);
    // Also require the normal host proof's visible effect after edge tolerance.
    const visible = marks(drawn, without, 24).reduce((n, v) => n + v, 0);
    assert.ok(visible > 8, "no visible effect from removing the declaration");
    return { changed, visible, maxRGB, controlMaxRGB };
  };
}
