// Recompute the full series. A replay that differs from the archived evidence
// needs inspection, even when it changed in the right direction.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs";
import { join, resolve } from "node:path";
import { repoRoot } from "../chrome-models.mjs";
import { names, read, sizes } from "./models.mts";
import { scores } from "./measure.mts";

const archive = join(repoRoot, ".github/pr-evidence/flutter-strut-resets");
const out = resolve(process.argv[2] ?? archive);
const hashes: Record<string, string> = {};
function fingerprint(file: string) {
  hashes[file] = createHash("sha256")
    .update(fs.readFileSync(join(out, file)))
    .digest("hex");
}

for (const [w, h] of sizes) {
  for (const name of names) {
    for (const side of ["native", "dui"]) {
      const phases =
        side === "native"
          ? ["before", "given", "restored", "cold", "absent"]
          : ["before", "given", "ordered", "removed", "omitted"];
      for (const phase of phases) {
        const key = w + "x" + h + "/" + side + "/" + name + "-" + phase;
        if (side === "native") fingerprint(key + ".json");
        for (const scale of [1, 2]) {
          const png = key + "-" + scale + ".png";
          fingerprint(png);
          if (side === "dui") fingerprint(png + ".json");
        }
      }
    }
  }
}

const rows = scores(out);
assert.equal(rows.length, 28);
for (const row of rows) {
  for (const match of [row.control, row.set, row.fresh]) {
    assert.ok(match.rect);
    assert.equal(match.width, 3);
    assert.equal(match.advances, 2);
  }
  assert.equal(row.fresh.baseline, 3);
  assert.equal(row.set.baseline, row.probe === "paragraph" ? 0 : 3);
  assert.equal(row.control.baseline, row.probe === "leading" ? 0 : 3);
  assert.deepEqual(row.given, row.ordered);
  assert.deepEqual(row.before, row.removed);
  assert.equal(row.precedence.changed, 0);
  assert.equal(row.reset.changed, 0);
  assert.ok(row.orderedChange.visible > 8, row.probe);
  assert.notDeepEqual(
    row.given.lines.map((l) => l.baseline),
    row.before.lines.map((l) => l.baseline),
  );
  if (row.probe !== "leading") assert.ok(row.directChange.visible > 8, row.probe);
  assert.ok(row.sdkColdChange.visible > 8, row.probe);
  assert.equal(row.sdkChange.visible > 8, row.probe !== "paragraph");
}
const evidence = { hashes, rows };
if (out !== archive)
  fs.writeFileSync(join(out, "results.json"), JSON.stringify(evidence, null, 2) + "\n");
if (process.argv[3] === "--record") {
  assert.notEqual(out, archive);
  console.log("Wrote measurements to", out);
} else {
  assert.deepEqual(evidence, read(join(archive, "results.json")));
}
console.log(
  "Checked",
  rows.length,
  "reset comparisons and",
  Object.keys(hashes).length,
  "SDK records, GPUI reports and pictures",
);
