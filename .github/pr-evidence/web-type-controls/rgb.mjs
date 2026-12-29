// Measure actual RGB channels at identical coordinates. These diagnostics
// neither adjust pixels nor participate in the ordinary verdict.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { createHash } from "node:crypto";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { difference, exactMarks } from "../../../adapters/render-gpui/scripts/picture-diff.mjs";

const [out, parent] = process.argv.slice(2);
const json = (path) => JSON.parse(fs.readFileSync(path));
function measure(a, b) {
  const total = a.width * a.height;
  const count = (limit) => exactMarks(a, b, limit).reduce((n, v) => n + v, 0);
  const raw = count(2);
  let peak = 0;
  for (let i = 0; i < total; i++)
    for (let c = 0; c < 3; c++)
      peak = Math.max(peak, Math.abs(a.pixels[i * a.channels + c] - b.pixels[i * b.channels + c]));
  return [difference(a, b, 24).pixels, raw, (100 * raw) / total, peak, count(24)];
}
const columns = ["ordinary_px", "rgb_gt2", "rgb_gt2_pct", "peak", "rgb_gt24"];
const rows = [["width", "height", "group", "name", ...columns]];
const changes = [
  [
    "width",
    "model",
    "model_sha256",
    ...["parent", "current", "change"].flatMap((p) => columns.map((c) => p + "_" + c)),
    "parent_warnings",
    "current_warnings",
  ],
];
const table = (name, lines) =>
  fs.writeFileSync(join(out, name + ".tsv"), lines.map((row) => row.join("\t")).join("\n") + "\n");
for (const width of ["390", "1440"]) {
  const manifest = json(join(out, "variants-" + width, "manifest.json"));
  const groups = [
    ["candidate", width, "results"],
    ["broader", "other-" + width, "other"],
    ["controls", join(width, "controls"), "checks"],
  ];
  for (const [group, folder, file] of groups) {
    for (const row of json(join(out, file + "-" + width + ".json"))) {
      const path = (side) => join(out, folder, side, row.name + ".png");
      const current = readPng(path("dui")),
        chrome = readPng(path("chrome"));
      const m = measure(current, chrome);
      assert.equal(m[0], row.pixels, row.name);
      const id =
        group === "controls"
          ? (Object.keys(manifest.cases).find((key) => manifest.cases[key] === row.name) ??
            row.name)
          : row.name;
      rows.push([width, current.height, group, id, ...m]);
      if (!parent || group !== "candidate") continue;
      const model = fs.readFileSync(join(out, width, "models", row.name));
      assert.ok(model.equals(fs.readFileSync(join(parent, "models", row.name))), row.name);
      const before = join(parent, width, "dui", row.name + ".png");
      const image = readPng(before);
      const warnings = (f) =>
        json(f + ".json")
          .unrenderable.map((issue) => issue.property)
          .join(" ") || "-";
      changes.push([
        width,
        row.name,
        createHash("sha256").update(model).digest("hex"),
        ...measure(image, chrome),
        ...m,
        ...measure(image, current),
        warnings(before),
        warnings(path("dui")),
      ]);
    }
  }
  const selected = rows.filter((r) => r[0] === width && r[2] === "candidate");
  assert.equal(selected.length, 23);
  console.log(
    width,
    "total candidate RGB > 2",
    selected.reduce((n, r) => n + r[5], 0),
    "across 23 frames",
  );
}
table("rgb", rows);
if (parent) table("before-after", changes);
