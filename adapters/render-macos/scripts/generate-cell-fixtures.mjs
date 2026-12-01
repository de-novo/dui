#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { cellCases, encodeCell } from "./cell-fixtures.mjs";

const adapterRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const out = path.join(adapterRoot, "fixtures/cells");
fs.rmSync(out, { recursive: true, force: true });
fs.mkdirSync(out, { recursive: true });
const manifest = [];
for (const item of cellCases()) {
  const name = encodeCell(item.cell);
  const fixture = `adapters/render-macos/fixtures/cells/${name}.json`;
  fs.writeFileSync(path.join(adapterRoot, "../..", fixture), `${JSON.stringify(item.model(), null, 2)}\n`);
  const checks = {};
  for (const [viewport, assertion] of Object.entries(item.assertions)) {
    const assertPath = `adapters/render-macos/fixtures/cells/${name}.${viewport}.assert.json`;
    fs.writeFileSync(path.join(adapterRoot, "../..", assertPath), `${JSON.stringify(assertion, null, 2)}\n`);
    checks[viewport] = assertPath;
  }
  manifest.push({ cell: item.cell, fixture, checks, mapping: item.mapping });
}
fs.writeFileSync(
  path.join(adapterRoot, "fixtures/cells/manifest.json"),
  `${JSON.stringify({ count: manifest.length, cells: manifest }, null, 2)}\n`,
);
console.log(`generated ${manifest.length} cell fixtures`);
