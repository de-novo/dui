#!/usr/bin/env node
// Validates adapter fixture models with the canonical dui-core parser/validator.

import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { repoRoot } from "./cells.mjs";

const adapterRoot = path.resolve(repoRoot, "adapters/render-gpui");
const validator =
  process.env.GPUI_VALIDATOR ?? path.join(adapterRoot, "target/debug/validate-fixture");
if (!fs.existsSync(validator)) {
  console.error(`dui-core fixture validator not found: ${validator}`);
  console.error(
    "build it with: cargo build --locked --manifest-path adapters/render-gpui/Cargo.toml --bin validate-fixture, or set GPUI_VALIDATOR",
  );
  process.exit(2);
}
const fixtureRoot = path.join(adapterRoot, "fixtures");
const fixtures = [];
function collect(directory) {
  for (const entry of fs.readdirSync(directory, { withFileTypes: true })) {
    const file = path.join(directory, entry.name);
    if (entry.isDirectory()) collect(file);
    else if (
      entry.name.endsWith(".json") &&
      !entry.name.endsWith(".assert.json") &&
      entry.name !== "manifest.json"
    )
      fixtures.push(file);
  }
}
collect(fixtureRoot);
let failed = false;
for (const fixture of fixtures) {
  const run = spawnSync(validator, [fixture], { encoding: "utf8" });
  if (run.status !== 0) {
    process.stdout.write(run.stdout);
    process.stderr.write(run.stderr);
    failed = true;
  }
}
if (failed) process.exit(1);
console.log(`dui-core fixture validation ok: ${fixtures.length} fixtures`);
