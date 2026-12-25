#!/usr/bin/env node
// Validate every model with dui-core and archive metadata with the viewer's parsers.

import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

const repoRoot = path.resolve(import.meta.dirname, "../../..");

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
      // The workspace fixture is an npm project, so its package files are not models.
      // The committed verdicts of the comparisons are not models either.
      !["manifest.json", "package.json", "package-lock.json", "picture-verdicts.json", "platform-verdicts.json"].includes(entry.name)
    )
      fixtures.push(file);
  }
}
collect(fixtureRoot);
let failed = false;
for (const fixture of fixtures) {
  const relative = path.relative(fixtureRoot, fixture);
  const metadata = relative === path.join("workspace", "dui.json") ||
    (relative.startsWith(`showcase${path.sep}`) &&
      /^(projects|runs|graph|overview|comments|diff|source-inputs)\.json$/.test(path.basename(fixture)));
  const args = metadata ? ["--viewer-metadata", fixture] : [fixture];
  const run = spawnSync(validator, args, { encoding: "utf8" });
  if (run.status !== 0) {
    process.stdout.write(run.stdout);
    process.stderr.write(run.stderr);
    failed = true;
  }
}
if (failed) process.exit(1);
console.log(`GPUI fixture validation ok: ${fixtures.length} fixtures`);
