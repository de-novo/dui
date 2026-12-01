#!/usr/bin/env node
// Compares exported element bounds from GPUI and the web reference by data-dui-node id.
// This is a renderer-consistency report, not a pixel-diff gate.

import fs from "node:fs";

const [webPath, gpuiPath, outPath] = process.argv.slice(2);
if (!webPath || !gpuiPath) {
  console.error("usage: node compare-bounds.mjs WEB.json GPUI.json [--out report.json]");
  process.exit(2);
}
const read = (path) => new Map(JSON.parse(fs.readFileSync(path, "utf8")).map((box) => [box.id, box]));
const web = read(webPath);
const gpui = read(gpuiPath);
const rows = [];
for (const [id, expected] of web) {
  const actual = gpui.get(id);
  if (!actual) {
    rows.push({ id, missingInGpui: true });
    continue;
  }
  const deltas = Object.fromEntries(
    ["x", "y", "width", "height"].map((key) => [key, actual[key] - expected[key]]),
  );
  const maxAbsDelta = Math.max(...Object.values(deltas).map((value) => Math.abs(value)));
  if (maxAbsDelta > 2) rows.push({ id, deltas, maxAbsDelta, web: expected, gpui: actual });
}
const report = {
  compared: web.size,
  gpuiOnly: [...gpui.keys()].filter((id) => !web.has(id)),
  differing: rows,
};
const json = JSON.stringify(report, null, 2) + "\n";
if (outPath === "--out" && process.argv[5]) fs.writeFileSync(process.argv[5], json);
else console.log(json);
