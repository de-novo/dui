// Reuse a saved capture only after an independent run reproduced every byte.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { sizes } from "../android-lengths/controls.mts";
import { cases } from "./controls.mts";
const [saved, fresh] = process.argv.slice(2);
const baseline = [...cases().layouts.keys()].filter((name) => !name.startsWith("fixed_"));
assert.equal(baseline.length, 99);
const pairs = [];
for (const [w, h] of sizes)
  for (const z of [1, 2]) {
    const key = w + "x" + h + "/" + z;
    const previous = join(saved, "sdk", key);
    const current = join(fresh, "sdk", key);
    const files = fs.readdirSync(previous);
    const expected = fs
      .readdirSync(current)
      .filter((f) => !f.startsWith("fixed_") && !f.endsWith(".positions"));
    assert.deepEqual(files.sort(), expected.sort());
    for (const file of files) {
      const original = join(previous, file),
        target = join(current, file);
      assert.ok(fs.readFileSync(original).equals(fs.readFileSync(target)), file);
      pairs.push({ original, target });
    }
  }
assert.equal(pairs.length, 616);
for (const { original, target } of pairs) fs.copyFileSync(original, target);
console.log("Reused", pairs.length, "identical SDK files");
