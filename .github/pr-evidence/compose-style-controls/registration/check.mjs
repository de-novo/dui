// Check a particular publication against the last ledger before either host.
// Run from the repository root, with the base commit available locally.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
const base = "019de562662aa70eaf60fa24d2cfda2eb8201ce7";
const prior = (path) =>
  JSON.parse(execFileSync("git", ["show", base + ":" + path], { maxBuffer: 32 * 1024 * 1024 }));
const read = (path) => JSON.parse(readFileSync(path));
const ledger = "adapters/render-gpui/fixtures/platform-verdicts.json";
const column = "rules/render/gpui.json";
const matrix = "rules/support-matrix.v1.json";
const before = prior(ledger),
  after = read(ledger);
const compose = read(join(import.meta.dirname, "../results/candidates.json"));
const android = read(join(import.meta.dirname, "../../android-lengths/findings.json"));
const views = Object.fromEntries(
  ["390x844", "1440x920"].flatMap((size) =>
    [1, 2].map((scale) => [size + "@" + scale + "x", "equal"]),
  ),
);
const added = new Set();
const seen = new Set(Object.keys(before.cells).map((k) => k.slice(k.indexOf(" ") + 1)));
for (const [variant, expected, count] of [
  ["compose-styles@metrics", compose, 92],
  ["android-lengths", android, 22],
]) {
  const host = variant.split("@")[0];
  assert.equal(Object.keys(expected).length, count);
  assert.equal(after.hosts[variant].host, host);
  assert.deepEqual(after.hosts[variant].options, ["--metric-lengths"]);
  delete after.hosts[variant];
  for (const [cell, proof] of Object.entries(expected)) {
    assert.ok(!added.has(cell) && !seen.has(cell), cell);
    added.add(cell);
    const key = variant + " " + cell;
    const result = after.cells[key];
    assert.match(result, /^same picture as the proven /);
    if (expected === compose) {
      assert.ok(result.startsWith("same picture as the proven " + proof[0][0] + " (light) with "));
      const observation = host + " " + cell;
      assert.deepEqual(after.series[observation], views);
      delete after.series[observation];
    } else assert.equal(result, proof);
    delete after.cells[key];
  }
  console.log(variant, count, "equivalent, 0 direct");
}
assert.deepEqual(after, before);
console.log(
  "Preserved",
  Object.keys(before.hosts).length,
  "hosts,",
  Object.keys(before.cells).length,
  "findings and",
  Object.keys(before.series).length,
  "mandatory series",
);
const old = prior(column).cells;
const current = read(column).cells;
assert.equal(old.length, current.length);
for (const [index, item] of old.entries()) {
  const actual = current[index];
  if (!added.delete(item.cell)) assert.deepEqual(actual, item);
  else {
    assert.equal(actual.cell, item.cell);
    assert.equal(item.status, "unsupported");
    assert.equal(item.reason, "no-official-renderer-proof");
    assert.equal(actual.status, "supported");
  }
}
assert.equal(added.size, 0);
const expected = prior(matrix).summary;
const summary = read(matrix).summary;
const comparisons = expected.hostComparisons;
comparisons.byPlatform.Android.equivalent += 22;
comparisons.byPlatform.Compose.equivalent += 92;
comparisons.distinctCells.equivalent += 114;
comparisons.raw.equivalent += 114;
comparisons.variants += 2;
assert.deepEqual(summary.hostComparisons, comparisons);
expected.gpuiExamples.nativeHost += 114;
expected.gpuiExamples.noOfficialProof -= 114;
assert.deepEqual(summary.gpuiExamples, expected.gpuiExamples);
console.log("114 distinct additions, all other column entries unchanged");
console.log(
  "Native examples",
  summary.gpuiExamples.nativeHost,
  "without an official proof",
  summary.gpuiExamples.noOfficialProof,
);
