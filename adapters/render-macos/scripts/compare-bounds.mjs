#!/usr/bin/env node
// Compares exported element bounds from SwiftUI and the web reference by data-dui-node id.
// This is a renderer-consistency report, not a pixel-diff gate.

import fs from "node:fs";

const [webPath, swiftuiPath, outPath] = process.argv.slice(2);
if (!webPath || !swiftuiPath) {
  console.error("usage: node compare-bounds.mjs WEB.json SwiftUI.json [--out report.json]");
  process.exit(2);
}
const read = (path) => new Map(JSON.parse(fs.readFileSync(path, "utf8")).map((box) => [box.id, box]));
const web = read(webPath);
const swiftui = read(swiftuiPath);
const rows = [];
for (const [id, expected] of web) {
  // Zero-area descendants of replaced form controls do not participate in layout comparison.
  if (expected.width === 0 && expected.height === 0) continue;
  const actual = swiftui.get(id);
  if (!actual) {
    rows.push({ id, missingInSwiftUI: true });
    continue;
  }
  const deltas = Object.fromEntries(
    ["x", "y", "width", "height"].map((key) => [key, actual[key] - expected[key]]),
  );
  const maxAbsDelta = Math.max(...Object.values(deltas).map((value) => Math.abs(value)));
  if (maxAbsDelta > 2) rows.push({ id, deltas, maxAbsDelta, web: expected, swiftui: actual });
}
const report = {
  compared: [...web.values()].filter((box) => box.width !== 0 || box.height !== 0).length,
  swiftuiOnly: [...swiftui.keys()].filter((id) => !web.has(id)),
  differing: rows,
};
const json = JSON.stringify(report, null, 2) + "\n";
if (outPath === "--out" && process.argv[5]) fs.writeFileSync(process.argv[5], json);
else console.log(json);
