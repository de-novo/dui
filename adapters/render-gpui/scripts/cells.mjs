#!/usr/bin/env node
// The render-cell inventory of the GPUI column. It is the inventory of the web column:
// adapters/render-web/src/cells.ts derives the cells from the model validator and writes them
// to rules/render/web.json, whose check keeps that file in step with the model. Both columns
// list the same cells, so the GPUI column takes their ids from there.

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const adapterRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
export const repoRoot = path.resolve(adapterRoot, "..", "..");

/** The ids of every render cell, in the order of the web column. */
export function generateCellIds() {
  const web = JSON.parse(fs.readFileSync(path.join(repoRoot, "rules/render/web.json"), "utf8"));
  const cells = web.cells.map((entry) => entry.cell);
  const duplicates = cells.filter((cell, index) => cells.indexOf(cell) !== index);
  if (duplicates.length) throw new Error(`duplicate cells: ${[...new Set(duplicates)].join(",")}`);
  return cells;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const cells = generateCellIds();
  console.log(JSON.stringify({ count: cells.length, cells }, null, 2));
}
