#!/usr/bin/env node
// Compares the boxes dui-layout gives a model with the boxes Chrome gives the same model
// through the web renderer. Usage:
//   node adapters/render-gpui/scripts/compare-chrome-boxes.mjs [--filter a,b] [--dir DIR]
//     [--width W --height H] [--tolerance PX] [--line-height PX]
// DIR holds model files (more than one folder: a,b); the default is the web renderer's
// fixtures. A root element without a font gets one that both sides have, because their
// default fonts differ. --line-height gives root elements without one a fixed line height,
// which hides differences in font metrics.

import fs from "node:fs";
import path from "node:path";
import { adapterRoot, drawInChrome, jobList, option, prepareModels, run } from "./chrome-models.mjs";

const tolerance = Number(option("--tolerance", "0.51"));
const out = path.join(adapterRoot, "target/chrome-boxes");
const names = prepareModels(out);
await Promise.all([
  run(path.join(adapterRoot, "target/debug/layout-boxes"), [jobList(out, "dui", names)]),
  drawInChrome(jobList(out, "chrome", names)),
]);

const read = (side, name) => JSON.parse(fs.readFileSync(path.join(out, side, name), "utf8"));
const rows = [];
let equal = 0;
for (const name of names) {
  const dui = read("dui", name);
  const chrome = read("chrome", name);
  if (dui.error || chrome.error) {
    rows.push({ name, worst: Infinity, text: dui.error ? `dui: ${dui.error}` : `chrome: ${chrome.error}` });
    continue;
  }
  const boxes = new Map(dui.map((box) => [box.id, box]));
  let worst = 0;
  let text = "";
  for (const box of chrome) {
    // A box without a layout box of its own has no geometry to compare.
    if (box.display === "contents" || box.display === "none" || box.placeholder) continue;
    const other = boxes.get(box.id);
    if (!other) {
      if (worst === 0) text = `${box.id}: missing in dui`;
      worst = Math.max(worst, 1);
      continue;
    }
    for (const side of ["x", "y", "width", "height"]) {
      const difference = Math.abs(box[side] - other[side]);
      if (difference > tolerance && difference > worst) {
        worst = difference;
        text = `${box.id}.${side}: chrome ${Math.round(box[side] * 100) / 100}, dui ${Math.round(other[side] * 100) / 100}`;
      }
    }
  }
  if (worst === 0) equal += 1;
  else rows.push({ name, worst, text });
}
rows.sort((a, b) => a.name.localeCompare(b.name));
for (const row of rows) console.log(`${row.name.replace(/\.json$/, "")}\t${row.text}`);
console.log(`${equal} of ${names.length} models have the same boxes as Chrome`);
