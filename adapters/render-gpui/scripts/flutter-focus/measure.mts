// Android comparisons still share this opaque-window metric.
import assert from "node:assert/strict";
import type { Picture } from "../pixels.mts";

export function different(a: Picture, b: Picture) {
  assert.deepEqual([a.width, a.height, a.channels], [b.width, b.height, b.channels]);
  assert.equal(a.channels, 4);
  let count = 0,
    gt2 = 0,
    peak = 0;
  for (let i = 0; i < a.pixels.length; i += 4) {
    if (a.pixels[i + 3] !== 255 || b.pixels[i + 3] !== 255)
      throw new Error("expected opaque windows");
    const gap = Math.max(
      Math.abs(a.pixels[i] - b.pixels[i]),
      Math.abs(a.pixels[i + 1] - b.pixels[i + 1]),
      Math.abs(a.pixels[i + 2] - b.pixels[i + 2]),
    );
    if (gap) count++;
    if (gap > 2) gt2++;
    peak = Math.max(peak, gap);
  }
  return { count, gt2, peak };
}
