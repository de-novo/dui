// SwiftUI's rasterizer can vary between runs. Check new reference pixels against
// the archive independently of both comparisons with GPUI.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { digest } from "./check.mts";
import { recorded } from "./records.mts";
const dir = process.argv[2];
const read = (folder: string) =>
  readFileSync(join(folder, "scores.tsv"), "utf8").trimEnd().split("\n").slice(1);
const rows = recorded(),
  previous = read(import.meta.dirname),
  current = read(dir);
assert.equal(previous.length, rows.length);
assert.equal(current.length, rows.length);
let count = 0;
for (const [index, row] of rows.entries()) {
  const [id, sdk, gpui, removed] = previous[index].split("\t");
  const [name, fresh, output, control] = current[index].split("\t");
  assert.equal(id, row.id);
  assert.deepEqual([name, output, control], [id, gpui, removed]);
  if (sdk === fresh) continue;
  const original = readPng(
    join(import.meta.dirname, "visuals", row.width + "x" + row.height, "sdk", id + ".png"),
  );
  const now = readPng(join(dir, id + "-sdk.png"));
  assert.equal(digest(original), sdk);
  assert.equal(digest(now), fresh);
  assert.equal(now.pixels.length, original.pixels.length);
  let peak = 0,
    changed = 0,
    over2 = 0;
  for (let i = 0; i < original.pixels.length; i += 4) {
    let delta = 0;
    for (let c = 0; c < 4; c++)
      delta = Math.max(delta, Math.abs(original.pixels[i + c] - now.pixels[i + c]));
    if (delta) changed++;
    if (delta > 2) over2++;
    peak = Math.max(peak, delta);
  }
  console.log(id, "SDK repeat", changed, "pixels changed,", over2, "over two levels, peak", peak);
  assert.ok(over2 <= 8 && peak <= 24, id);
  count++;
}
console.log(rows.length - count, "identical SDK captures,", rows.length, "identical GPUI captures");
