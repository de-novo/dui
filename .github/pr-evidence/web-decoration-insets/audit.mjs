// Exact RGBA statistics are additional measurements. The ordinary comparison
// still decides whether a picture is equal. The effect and omission checks
// below also reject empty, shifted and insensitive controls.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { difference } from "../../../adapters/render-gpui/scripts/picture-diff.mjs";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
const [out, controls, save] = process.argv.slice(2);
const read = (file) => JSON.parse(fs.readFileSync(file));
const inputs = read(join(controls, "manifest.json"));
const summary = [];
function picture(dir, side, file) {
  const path = join(dir, side, file + ".png");
  return { png: readPng(path), report: read(path + ".json") };
}
function line(p) {
  const { width, height, channels, pixels } = p;
  let x1 = width,
    x2 = -1,
    y1 = height,
    y2 = -1,
    total = 0;
  for (let y = 0; y < height; y++)
    for (let x = 0; x < width; x++) {
      const i = (y * width + x) * channels,
        r = pixels[i] - pixels[i + 1];
      if (r <= 0) continue;
      x1 = Math.min(x, x1);
      x2 = Math.max(x + 1, x2);
      y1 = Math.min(y, y1);
      y2 = Math.max(y + 1, y2);
      total += r;
    }
  assert.ok(x1 < x2 && y1 < y2, "no red line");
  return { x1, x2, y1, y2, total };
}
function delta(a, b) {
  assert.equal(a.width, b.width);
  assert.equal(a.height, b.height);
  let full = 0,
    ink = 0;
  for (let i = 0, j = 0; i < a.pixels.length; i += a.channels, j += b.channels) {
    if (
      a.pixels[i] === b.pixels[j] &&
      a.pixels[i + 1] === b.pixels[j + 1] &&
      a.pixels[i + 2] === b.pixels[j + 2] &&
      (a.channels === 3 ? 255 : a.pixels[i + 3]) === (b.channels === 3 ? 255 : b.pixels[j + 3])
    )
      continue;
    full++;
    if (a.pixels[i] > a.pixels[i + 1] || b.pixels[j] > b.pixels[j + 1]) ink++;
  }
  return { full, ink };
}
function checked(dir, side, file) {
  const { png, report } = picture(dir, side, file);
  if (side === "chrome") assert.deepEqual(report, []);
  else {
    assert.equal(report.error, undefined);
    for (const key of ["unrenderable", "unresolved", "open"])
      assert.deepEqual(report[key], [], key);
    assert.ok(report.boxes.length > 0 && report.texts.length > 0);
  }
  return { png, report };
}
function shifts(a, b) {
  return [a.x1 - b.x1, b.x2 - a.x2];
}
function effect(side, row, shots) {
  const { original, contrast, omitted, reset } = shots;
  if (side === "dui")
    for (const key of ["boxes", "texts"])
      for (const changed of [contrast, omitted, reset])
        assert.deepEqual(changed.report[key], original.report[key], key);
  assert.deepEqual(delta(reset.png, omitted.png), { full: 0, ink: 0 }, "zero vs omitted");
  const diff = delta(original.png, omitted.png),
    other = delta(original.png, contrast.png);
  for (const d of [diff, other])
    assert.ok(d.ink > 0 && d.full === d.ink, "no isolated line effect");
  const omissionScore = difference(original.png, omitted.png, 24).pixels;
  const contrastScore = difference(original.png, contrast.png, 24).pixels;
  assert.ok(
    omissionScore > 8 && contrastScore > 8,
    "a wrong picture passes the ordinary comparison",
  );
  const target = line(original.png),
    base = line(omitted.png);
  const positions = shifts(target, base);
  assert.deepEqual([target.y1, target.y2], [base.y1, base.y2], "moved line");
  const index = row.side === "Start" ? 0 : 1;
  if (row.form === "auto") assert.deepEqual(positions, [2, 2]);
  else assert.ok(positions[index] > 0 && positions[1 - index] === 0, "wrong logical edge");
  if (row.form === "length@px") {
    const neg = shifts(line(shots.negative.png), base);
    assert.ok(neg[index] < 0 && neg[1 - index] === 0, "missing extension");
    const rtl = shifts(line(shots.rtl.png), line(shots.rtlBase.png));
    assert.ok(rtl[1 - index] === 16 && rtl[index] === 0, "wrong RTL edge");
  }
  if (row.form === "clamp") {
    for (const k of ["low", "middle", "high"])
      assert.deepEqual(delta(shots[k].png, original.png), { full: 0, ink: 0 }, k);
    assert.ok(delta(shots.wrong.png, original.png).ink > 8);
  }
  return { target, base, omissionScore, contrastScore, contrast: other.ink, omission: diff.ink };
}
for (const [file, row] of Object.entries(inputs)) {
  const rec = { file };
  summary.push(rec);
  try {
    const pics = {};
    for (const side of ["chrome", "dui"]) {
      const original = checked(out, side, file);
      pics[side] = original.png;
      const shots = { original };
      for (const [k, f] of Object.entries({
        contrast: row.contrast,
        omitted: row.omitted,
        reset: row.reset,
        ...row.controls,
      }))
        shots[k] = checked(join(out, "controls"), side, f);
      rec[side] = effect(side, row, shots);
    }
    rec.exact = delta(pics.chrome, pics.dui);
  } catch (e) {
    rec.failure = String(e.message).slice(0, 220);
    console.log(file, rec.failure);
  }
}
fs.writeFileSync(save, JSON.stringify(summary, null, 2) + "\n");
const failures = summary.filter((r) => r.failure);
console.log("recorded", summary.length, "failed", failures.length);
assert.equal(summary.length, 74);
assert.equal(failures.length, 0);
