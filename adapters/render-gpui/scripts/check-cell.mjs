#!/usr/bin/env node
// Re-runs the official-renderer proof for one cell at 390x844 and 1440x920.

import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { VIEWPORTS, encodeCell } from "./cell-fixtures.mjs";

const adapterRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const cell = process.argv[process.argv.indexOf("--cell") + 1];
if (!cell || cell.startsWith("--")) {
  console.error("usage: node adapters/render-gpui/scripts/check-cell.mjs --cell CELL_ID");
  process.exit(2);
}
const manifest = JSON.parse(fs.readFileSync(path.join(adapterRoot, "fixtures/cells/manifest.json"), "utf8"));
const entry = manifest.cells.find((item) => item.cell === cell);
if (!entry) {
  console.error(`cell is not in the proof manifest: ${cell}`);
  process.exit(2);
}
const results = [];
for (const viewport of VIEWPORTS) {
  const key = `${viewport.width}x${viewport.height}`;
  const output = path.join(adapterRoot, `target/cell-proof/${encodeCell(cell)}.${key}.png`);
  const boundsOut = path.join(adapterRoot, `target/cell-proof/${encodeCell(cell)}.${key}.layout.json`);
  const run = spawnSync(
    process.execPath,
    [
      path.join(adapterRoot, "scripts/capture.mjs"),
      "--input",
      entry.fixture,
      "--width",
      String(viewport.width),
      "--height",
      String(viewport.height),
      "--out",
      output,
      "--bounds-out",
      boundsOut,
      "--assert",
      entry.checks[key],
    ],
    { encoding: "utf8" },
  );
  results.push({ viewport: key, status: run.status, stdout: run.stdout.trim(), stderr: run.stderr.trim() });
  if (run.status !== 0) {
    console.error(JSON.stringify({ cell, ok: false, results }, null, 2));
    process.exit(run.status ?? 1);
  }
}
console.log(JSON.stringify({ cell, ok: true, results }, null, 2));
