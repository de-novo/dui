import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { decodePng } from "../../renderer-geometry-visible/png.mjs";

const root = process.argv[2];
const cases = [];
for (const [w, h] of [
  [390, 844],
  [1440, 920],
]) {
  for (const s of [1, 2]) {
    const dir = join(root, w + "-" + s);
    let source;
    const rows = [];
    for (const [mode, y] of [
      ["source", 34],
      ["target", 34],
      ["repeat", 34],
      ["no-spacing", 28],
      ["no-top-margin", 25],
    ]) {
      const meta = JSON.parse(readFileSync(join(dir, mode + ".json")));
      const png = readFileSync(join(dir, mode + ".png"));
      const hash = createHash("sha256").update(png).digest("hex");
      assert.equal(hash, meta.capture.sha256);
      const image = decodePng(png);
      assert.deepEqual([image.width, image.height], [w * s, h * s]);
      assert.deepEqual(meta.bounds, { first: [0, 0, 40, 12], second: [0, y, 24, 10] });
      assert.equal(meta.gtk, "4.24.1");
      if (mode === "source") source = image.data;
      let changed = 0;
      for (let py = 0; py < image.height; py++) {
        for (let px = 0; px < image.width; px++) {
          const red = px < 40 * s && py < 12 * s;
          const blue = px < 24 * s && py >= y * s && py < (y + 10) * s;
          const i = 4 * (py * image.width + px);
          const rgb = image.data.readUInt32BE(i);
          const expected = red ? 0xff0000ff : blue ? 0x0000ffff : 0xffffffff;
          if (rgb !== expected)
            throw Error(mode + " unexpected RGBA at " + [px, py] + ": " + rgb.toString(16));
          if (rgb !== source.readUInt32BE(i)) changed++;
        }
      }
      assert.equal(changed, 2 * (34 - y) * 24 * s * s);
      rows.push({ mode, secondY: y, sha256: hash, changedPixels: changed });
    }
    cases.push({ width: w, height: h, scale: s, pixelsPerFrame: w * h * s * s, rows });
  }
}
writeFileSync(join(root, "report.json"), JSON.stringify({ gtk: "4.24.1", cases }, null, 2) + "\n");
