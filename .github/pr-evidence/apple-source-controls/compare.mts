import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { createHash } from "node:crypto";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { marks } from "../../../adapters/render-gpui/scripts/picture-diff.mjs";
import { checkRows, type Row, series } from "./source.mts";
const dir = process.argv[2];
const rows: Row[] = JSON.parse(readFileSync(join(dir, "facts.json"), "utf8"));
checkRows(rows);
const digest = (bytes: Uint8Array) => createHash("sha256").update(bytes).digest("hex");
const scores = [
  "id\tnativeSHA256\tgpuiSHA256\trgbDifferent\tmaxRGB\talphaDifferent\tedgeMarks\tnativeVisible\tgpuiVisible\tmaskMismatch\tremovedEqual\tpass",
];
type Image = { width: number; height: number; channels: number; pixels: Uint8Array };
function visible(a: Image, b: Image) {
  return marks(a, b, 24).reduce((n: number, v: number) => n + v, 0);
}
function differs(a: Uint8Array, b: Uint8Array, i: number) {
  return Math.max(
    Math.abs(a[i] - b[i]),
    Math.abs(a[i + 1] - b[i + 1]),
    Math.abs(a[i + 2] - b[i + 2]),
  );
}
const pass = new Map(series.map((s) => [s, 0]));
for (const row of rows) {
  const { id, variant, series: name } = row;
  const width = row.width * row.scale,
    height = row.height * row.scale;
  function host(key: string) {
    const pixels = readFileSync(join(dir, key + ".rgba"));
    assert.equal(pixels.length, width * height * 4);
    return { width, height, channels: 4, pixels };
  }
  function draw(key: string) {
    const file = join(dir, key + ".png");
    const report = JSON.parse(readFileSync(file + ".json", "utf8"));
    assert.equal(report.error, undefined);
    for (const issues of [report.open, report.unresolved, report.unrenderable])
      assert.deepEqual(issues, []);
    const actual = Object.fromEntries(
      report.boxes.map(({ id, x, y, width, height }: Record<string, number | string>) => [
        id,
        [x, y, width, height],
      ]),
    );
    assert.equal(Object.keys(actual).length, report.boxes.length);
    const root = [0, 0, row.width, row.height];
    const f = row.facts;
    if ("parent" in f) {
      // The report is indexed by element ID. The last instance wins.
      const [x, y, w, h] = f.tile;
      const tile = [f.outer[0] + x + (f.count - 1) * f.dx, f.outer[1] + y, w, h];
      assert.deepEqual(actual, { root, parent: f.outer, child: f.outer, tile });
    } else {
      assert.deepEqual(actual, { root, parent: root, child: f.frame });
    }
    const picture = readPng(file);
    assert.deepEqual([picture.width, picture.height, picture.channels], [width, height, 4]);
    return picture;
  }
  const native = host(id),
    gpui = draw(id);
  const off = id.replace(/(literal|bound)$/, "off");
  const sdkOff = variant === "off" ? native : host(off);
  const gpuiOff = variant === "off" ? gpui : draw(off);
  const a = native.pixels,
    b = gpui.pixels;
  let rgb = 0,
    max = 0,
    alpha = 0,
    mismatch = 0;
  for (let i = 0; i < a.length; i += 4) {
    const error = differs(a, b, i);
    if (error) rgb++;
    max = Math.max(max, error);
    if (a[i + 3] !== b[i + 3] || a[i + 3] !== 255) alpha++;
    if (differs(a, sdkOff.pixels, i) > 0 !== differs(b, gpuiOff.pixels, i) > 0) mismatch++;
  }
  const edge = visible(native, gpui);
  const sn = visible(native, sdkOff),
    sg = visible(gpui, gpuiOff);
  const removed =
    variant === "bound"
      ? Buffer.compare(draw(id.replace(/bound$/, "removed")).pixels, gpuiOff.pixels) === 0
      : null;
  const ok =
    max <= 2 &&
    alpha === 0 &&
    edge === 0 &&
    mismatch === 0 &&
    removed !== false &&
    (variant === "off" || (sn > 8 && sg > 8));
  if (ok) pass.set(name, (pass.get(name) ?? 0) + 1);
  scores.push(
    [id, digest(a), digest(b), rgb, max, alpha, edge, sn, sg, mismatch, removed ?? "-", ok].join(
      "\t",
    ),
  );
}
writeFileSync(join(dir, "scores.tsv"), scores.join("\n") + "\n");
for (const [name, count] of pass) console.log(name, count, "of 24");
for (const [name, count] of pass)
  assert.equal(count, 24, "incomplete or failing " + name + " comparisons");
