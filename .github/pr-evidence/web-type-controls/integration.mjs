// Compare the complete generated data against the frozen detached-offset base.
// A second browser picture can verify a native cell without changing its owner.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

const base = "ba5f2c7c9376532d429802571959d034e366b20f";
const typographyParent = "f9f46b186c940e4b149c0108606944199479b38e";
const old = (file, revision = base) =>
  execFileSync("git", ["show", revision + ":" + file], { maxBuffer: 64 * 1024 * 1024 });
const data = (file) => JSON.parse(readFileSync(file));
const ledger = "adapters/render-gpui/fixtures/platform-verdicts.json";
assert.ok(readFileSync(ledger).equals(old(ledger)), "host evidence changed");
const prior = JSON.parse(old(ledger, typographyParent + "^1")).cells;
const attributed = JSON.parse(old(ledger, typographyParent));
const { cells, series } = data(ledger);
assert.equal(Object.keys(prior).length, 2397);
for (const [key, value] of Object.entries(prior))
  assert.deepEqual(attributed.cells[key], value, key);
const catalyst = Object.keys(attributed.cells).filter((key) => !(key in prior));
assert.equal(catalyst.length, 20);
assert.ok(catalyst.every((key) => key.startsWith("mac-catalyst-attributed-text@metrics ")));
for (const [key, value] of Object.entries(attributed.cells))
  assert.deepEqual(cells[key], value, key);
for (const [key, value] of Object.entries(attributed.series))
  assert.deepEqual(series[key], value, key);

const offsets = Object.keys(cells).filter((key) => !(key in attributed.cells));
assert.equal(Object.keys(cells).length, 2452);
assert.equal(Object.keys(series).length, 211);
assert.equal(offsets.length, 35);
const prefix = "mac-catalyst-detached-custom-background style.popoverArrowOffset=";
for (const key of offsets) {
  assert.ok(key.startsWith(prefix), key);
  assert.match(
    cells[key],
    key === prefix + "length:dp"
      ? /^shown in top-given /
      : /^same picture as the proven top-given /,
  );
  assert.deepEqual(
    series[key],
    {
      "1440x920@1x": "equal",
      "1440x920@2x": "equal",
      "390x844@1x": "equal",
      "390x844@2x": "equal",
    },
    key,
  );
}
assert.ok(offsets.includes(prefix + "length:dp"));

const forms = readFileSync(new URL("./inputs.tsv", import.meta.url), "utf8")
  .trim()
  .split("\n")
  .slice(1);
const expected = new Set();
const overlaps = new Set();
for (const row of forms) {
  const [property, , values] = row.split("\t");
  if (values === "-") continue;
  for (const value of values.split(" ")) {
    const key = "style." + property + "=" + value;
    expected.add(key);
    if (/^(shown in |same picture as the proven )/.test(cells["compose-styles " + key] ?? ""))
      overlaps.add(key);
  }
}
const added = expected.difference(overlaps);
assert.equal(expected.size, 23);
assert.equal(overlaps.size, 6);
assert.equal(added.size, 17);
function verify(file, keys, field = "cells") {
  const before = JSON.parse(old(file)),
    after = data(file);
  const index = (v) => (Array.isArray(v) ? Object.fromEntries(v.map((row) => [row.cell, row])) : v);
  const a = index(before[field]),
    b = index(after[field]);
  if (Array.isArray(before[field]))
    assert.deepEqual(
      before[field].map((r) => r.cell),
      after[field].map((r) => r.cell),
    );
  delete before[field];
  delete after[field];
  assert.deepEqual(before, after, file);
  const changed = new Set();
  for (const key of new Set([...Object.keys(a), ...Object.keys(b)])) {
    if (JSON.stringify(a[key]) === JSON.stringify(b[key])) continue;
    changed.add(key);
    if (field === "pictures") {
      assert.equal(a[key], undefined);
      assert.equal(b[key], "equal");
    } else if (file.startsWith("rules/")) {
      assert.equal(a[key].status, "unsupported");
      assert.equal(b[key].status, "supported");
    } else assert.equal(a[key], undefined);
  }
  assert.deepEqual(changed, keys, file);
  console.log(file, changed.size, "changes");
}
verify("rules/render/web.json", expected);
verify("rules/render/gpui.json", added);
verify("adapters/render-web/fixtures/cell-sets/style.font.json", expected);
verify(
  "adapters/render-gpui/fixtures/picture-verdicts.json",
  new Set([...expected].map((key) => key.replace("=", "--"))),
  "pictures",
);

// Reconstruct all permitted count changes and require the whole matrix to agree.
const matrix = "rules/support-matrix.v1.json";
const target = JSON.parse(old(matrix));
function gain(row, web, unique) {
  row.renderers.web.supported += web;
  row.renderers.gpui.supported += unique;
  row.gpuiExamples.chrome += unique;
  row.gpuiExamples.noOfficialProof -= unique;
}
for (const row of target.modelProperties) {
  const count = (set) =>
    [...set].filter((key) => key.startsWith("style." + row.property + "=")).length;
  gain(row, count(expected), count(added));
}
const summary = target.summary;
gain(summary, 23, 17);
summary.modelPropertiesWithoutRendererSupport -= 3;
summary.gpuiChromeTestable.noWebForm -= 17;
summary.gpuiChromeTestable.total += 17;
summary.gpuiChromeTestable.supported += 17;
const { Web, Compose } = summary.sourcePlatforms;
for (const [row, count] of [
  [Web, 17],
  [Compose, 2],
]) {
  row.gpuiExamples.chrome += count;
  row.gpuiExamples.noOfficialProof -= count;
}
Web.noneSupportedGpui -= 3;
Web.withoutGpuiExample -= 3;
Compose.partialGpui--;
assert.deepEqual(data(matrix), target);
console.log(
  "2452 findings (2397 prior + 20 attributed + 35 custom offsets), all 211 series and warnings unchanged",
);
console.log("6 Compose proofs retained, 17 new GPUI cells, all compiled inputs unchanged");
