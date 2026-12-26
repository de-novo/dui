// Extract only SDK data. No DUI render contributes to the reference.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { createHash } from "node:crypto";
import { readPng, writePng } from "../../../adapters/render-gpui/scripts/png.mjs";
const sha = (data: Buffer) => createHash("sha256").update(data).digest("hex");
const home = import.meta.dirname;
const inputs: Record<string, unknown> = {};
const views = [];
for (const [width, height] of [
  [1440, 920],
  [390, 844],
])
  for (const scale of [1, 2]) {
    const name = width + "x" + height + "-" + scale;
    const dir = join(process.argv[2], name);
    let boxes;
    const rgba: Record<string, string> = {};
    for (const scene of ["nested", "removed", "alternate", "mixed"]) {
      const row = JSON.parse(fs.readFileSync(join(dir, scene + ".json"), "utf8"));
      inputs[scene] ??= row.inputs;
      assert.deepEqual(row.inputs, inputs[scene]);
      boxes ??= row.observations;
      assert.deepEqual(row.observations, boxes);
      const bytes = fs.readFileSync(join(dir, scene + ".rgba"));
      assert.equal(bytes.length, width * height * scale * scale * 4);
      const path = join(home, name + "-sdk-" + scene + ".png");
      writePng(path, width * scale, height * scale, bytes);
      assert.ok(readPng(path).pixels.equals(bytes));
      rgba[scene] = sha(bytes);
    }
    views.push({ width, height, scale, boxes, rgba });
  }
const sha256 = sha(fs.readFileSync(join(home, "reference.swift")));
fs.writeFileSync(
  "rules/controls/measured/appkit-replicators.v1.json",
  JSON.stringify({ sha256, inputs, views }, null, 2) + "\n",
);
