// A row for every image, including unsupported insertion positions.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { different } from "../flutter-focus/measure.mts";
import { read, sizes } from "../metric-lengths/flutter.mts";
import { ready } from "../metric-lengths/proof.mts";
import { readPng } from "../png.mjs";

function one(sdk: string, out: string, w: number, h: number, z: number, name: string) {
  const scene = name.replace("-wide-delete", "-default").replace("-over-delete", "-implicit");
  const key = w + "x" + h + "/" + z,
    base = join(sdk, key, scene),
    file = join(out, key, name + ".png");
  const native = readPng(base + ".png");
  assert.deepEqual([native.width, native.height], [w * z, h * z]);
  const sdkRect = read(base + ".geometry.json");
  assert.equal(sdkRect.dpr, z);
  const { selection } = read(base + ".json");
  const report = read(file + ".json");
  ready(report);
  const field = report.boxes.find((b: { id: string }) => b.id === "case.0");
  assert.ok(field);
  const delta = different(native, readPng(file));

  if (name.endsWith("-under")) {
    const implicit = join(key, name.replace("-under", "-implicit") + ".png");
    assert.equal(different(native, readPng(join(sdk, implicit))).count, 0);
    assert.equal(different(readPng(file), readPng(join(out, implicit))).count, 0);
    const over = join(key, name.replace("-under", "-over") + ".png");
    assert.ok(different(native, readPng(join(sdk, over))).count > 0);
    assert.ok(different(readPng(file), readPng(join(out, over))).count > 0);
  }

  assert.equal(selection.baseOffset, selection.extentOffset);
  return {
    name,
    delta,
    line: [
      w,
      h,
      z,
      name,
      scene,
      selection.extentOffset,
      sdkRect.field,
      sdkRect.cursor,
      [field.x, field.y, field.width, field.height],
      delta.count,
      delta.gt2,
      delta.peak,
    ].join("\t"),
  };
}

export function observations(sdk: string, out: string) {
  const rows = [];
  for (const [w, h] of sizes)
    for (const z of [1, 2]) {
      const names = fs
        .readdirSync(join(out, w + "x" + h, String(z)))
        .filter((f) => f.endsWith(".png"))
        .sort();
      assert.equal(names.length, 66);
      for (const file of names) rows.push(one(sdk, out, w, h, z, file.slice(0, -4)));
    }
  const header = [
    "width",
    "height",
    "dpr",
    "model",
    "reference",
    "utf16",
    "sdkField",
    "sdkCursor",
    "duiField",
    "different",
    "overTwo",
    "peak",
  ].join("\t");
  const tsv = [header, ...rows.map((r) => r.line)].join("\n") + "\n";
  return { tsv, rows };
}
