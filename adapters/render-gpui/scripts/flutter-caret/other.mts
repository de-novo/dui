// Before/after regression controls only. These are not SDK comparisons.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { drawInDui, repoRoot } from "../chrome-models.mjs";
import { factTree } from "../style-cases.mjs";
import { read, sizes } from "../metric-lengths/flutter.mts";
import { material } from "./material.mts";
import { readPng } from "../png.mjs";
import { ready } from "../metric-lengths/proof.mts";
import { createHash } from "node:crypto";

const [sdk, out] = process.argv.slice(2);
const groups = [
  ["GTK", "style-caret_color"],
  ["GTK", "style-caret_ratio"],
  ["Compose", "style.caret_color-focused"],
  ["Flutter", "style.caret_size-material3"],
  ["Flutter", "style.caret_under_text-material3"],
  ["Flutter", "style.caret_over_text-material3"],
] as const;
fs.mkdirSync(out, { recursive: true });
const jobs: string[] = [];
for (const [platform, scene] of groups) {
  const file = join(
    repoRoot,
    "rules/controls/measured",
    platform.toLowerCase() + "-styles.v1.json",
  );
  const tree = factTree(platform)(read(file).cases[scene]);
  assert.ok(!tree.unresolvedStyle?.length, JSON.stringify(tree.unresolvedStyle));
  for (const [w, h] of sizes)
    for (const scale of [1, 2]) {
      const model = material(read(join(sdk, w + "x" + h, "1", "empty-default.json")), w, h);
      model.components[0].root.children = [tree];
      model.files[0].sha256 = createHash("sha256").update(fs.readFileSync(file)).digest("hex");
      const stem = join(out, [platform, scene, w, scale].join("-"));
      fs.writeFileSync(stem + ".json", JSON.stringify(model));
      jobs.push([stem + ".json", stem + ".png", w, h, scale, scale].join("\t"));
    }
}
const list = join(out, "jobs.tsv");
fs.writeFileSync(list, jobs.join("\n") + "\n");
await drawInDui(list);
const results = jobs.map((job) => {
  const [, file, w, h, z] = job.split("\t");
  const report = read(file + ".json");
  ready(report);
  const image = readPng(file);
  assert.deepEqual([image.width, image.height], [Number(w) * Number(z), Number(h) * Number(z)]);
  return {
    name: file.slice(out.length + 1),
    pixels: createHash("sha256").update(image.pixels).digest("hex"),
    boxes: report.boxes,
    texts: report.texts,
  };
});
fs.writeFileSync(join(out, "other.json"), JSON.stringify(results, null, 2) + "\n");
