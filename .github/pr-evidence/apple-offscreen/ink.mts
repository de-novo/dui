// Diagnose overlap without feeding a mask, bitmap or solved position into
// a model. Compare actual pixels at locations covered by two glyphs in
// the SDK's separated capture. The two advances have integral origins.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { inflateRawSync } from "node:zlib";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
const [dir, w, h, s] = process.argv.slice(2),
  scale = Number(s),
  stride = Number(w) * scale;
const sdk = (key: string) => inflateRawSync(fs.readFileSync(join(dir, key + ".deflate")));
const model = (key: string) => readPng(join(dir, key + ".png")).pixels;
const lines = [];
for (const ink of ["black", "default", "blue"]) {
  const path = ink + "-fixedGlyphAdvance-";
  const positions = (key: string) =>
    JSON.parse(fs.readFileSync(join(dir, path + key + ".json"), "utf8")).positions;
  const a = positions("other"),
    b = positions("given");
  const separated = sdk(path + "other"),
    tight = sdk(path + "given"),
    actual = model(path + "given");
  const count = new Uint8Array(stride * Number(h) * scale);
  // Split only in the clear gap between the preceding em and the next
  // measured origin. A side bearing need not be a whole pixel.
  const gap = Math.floor((a[1][0] - positions("omitted")[1][0]) / 2);
  assert.ok(gap > 0);
  for (let y = 0; y < Number(h) * scale; y++) {
    for (let n = 0; n < a.length; n++) {
      const left = Math.max(0, a[n][0] - gap);
      const right = (a[n + 1]?.[0] ?? a[n][3]) - gap;
      const at = y * stride;
      if (n > 0) assert.equal(separated[(at + left) * 4], 255);
      assert.equal(separated[(at + right - 1) * 4], 255);
      for (let x = left; x < right; x++)
        if (separated[4 * (at + x)] < 255) count[at + x - a[n][0] + b[n][0]]++;
    }
  }
  let outside = 0,
    overlap = 0,
    edges = 0;
  for (let p = 0; p < count.length; p++) {
    assert.equal(count[p] > 0, tight[4 * p] < 255, "ink failed to follow measured origins");
    if (count[p] > 1) overlap++;
    if (tight.readUInt32LE(p * 4) === actual.readUInt32LE(p * 4)) continue;
    if (count[p] > 1) edges++;
    else outside++;
  }
  lines.push([w + "x" + h + "-" + s, ink, overlap, edges, outside].join("\t"));
}
fs.writeFileSync(join(dir, "ink.tsv"), lines.join("\n") + "\n");
