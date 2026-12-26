// Coordinates are physical pixels. Test the circular-area hypothesis against
// the host without substituting its samples for the renderer's coverage.
import assert from "node:assert/strict";
import { join } from "node:path";
import { readPng } from "../png.mjs";
import { read, sizes } from "../metric-lengths/flutter.mts";
import { samePicture } from "../metric-lengths/proof.mts";
import { different } from "../flutter-focus/measure.mts";

export function coverage(r: number, x: number, y: number) {
  let area = 0;
  const steps = 128;
  for (let i = 0; i < steps; i++) {
    const dy = r - y - (i + 0.5) / steps;
    const dx = Math.sqrt(r * r - dy * dy);
    area += Math.min(1, Math.max(0, dx - (r - x - 1)));
  }
  return area / steps;
}
function measure(source: string, output: string, name: string, z: number) {
  const sdk = readPng(join(source, name + ".png"));
  const dui = readPng(join(output, name + ".png"));
  const delta = different(sdk, dui);
  const file = read(join(source, name + ".json")).tree;
  const facts = file.children[0].facts;
  const get = (path: string) => facts.find((f: { path: string }) => f.path === path).value;
  const ink = get("material.TextField.cursorColor")[0];
  const background = file.facts.find((f: { path: string }) => f.path === "widgets.Container.color")
    .value[0];
  const radius = get("widgets.EditableText.cursorRadius");
  assert.deepEqual(radius.x, radius.y);
  assert.equal(radius.x.unit, "dp");
  const r = radius.x.value * z;
  const [left, top, width, height] = read(join(source, name + ".geometry.json")).cursor.map(
    (n: number) => n * z,
  );
  assert.ok([left, top, width, height, r].every(Number.isInteger));
  assert.ok(2 * r <= Math.min(width, height));
  let asymmetric = 0,
    pixels = 0,
    paintedRedError = 0,
    areaRedError = 0;
  for (let y = 0; y < r; y++)
    for (let x = 0; x < r; x++) {
      const samples = new Set<number>();
      const expected = Math.round(background + (ink - background) * coverage(r, x, y));
      for (const col of [x, width - 1 - x])
        for (const row of [y, height - 1 - y]) {
          const i = 4 * ((top + row) * sdk.width + left + col);
          const actual = sdk.pixels[i];
          samples.add(actual);
          if (sdk.pixels.readUInt32LE(i) !== dui.pixels.readUInt32LE(i)) pixels++;
          paintedRedError += Math.abs(actual - dui.pixels[i]);
          areaRedError += Math.abs(actual - expected);
        }
      if (samples.size > 1) asymmetric++;
    }
  assert.equal(pixels, delta.count, "residual outside the four corners");
  return { name, r, pixels, asymmetric, paintedRedError, areaRedError };
}
export function corners(input: string, output: string) {
  const rows = [];
  for (const [w, h] of sizes)
    for (const z of [1, 2]) {
      const key = w + "x" + h + "/" + z,
        source = join(input, key),
        draw = join(output, key);
      for (const size of [23, 32]) {
        const square = size + "-square.png";
        samePicture(readPng(join(source, square)), readPng(join(draw, square)));
        for (const kind of ["round", "smaller"])
          rows.push({ w, h, z, ...measure(source, draw, size + "-" + kind, z) });
      }
    }
  return rows;
}
