import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import test from "node:test";
import { repoRoot } from "../chrome-models.mjs";
import { read } from "../metric-lengths/flutter.mts";
import { readProofs } from "../platform-proofs.mjs";
import { resources } from "./controls.mts";
import { archive, findings, fingerprints, publish, type Scores } from "./ledger.mts";
import { convert } from "./model.mts";
import type { Direct } from "./replay.mts";

const folder = join(archive, "source");
const direct: Direct = read(join(archive, "direct.json"));
const scores: Scores = read(join(archive, "scores.json"));
test("the retained controls reproduce the XML variants, viewport matrix and pixel fingerprints", (t) => {
  const tmp = fs.mkdtempSync(join(tmpdir(), "android-xml-"));
  t.after(() => fs.rmSync(tmp, { recursive: true, force: true }));
  resources(tmp);
  const files = fingerprints(folder);
  assert.deepEqual(
    files,
    read(join(repoRoot, "rules/controls/measured/android-lengths.v1.json")).inputs,
  );
  for (const key of Object.keys(files))
    if (key.startsWith("res/"))
      assert.ok(
        fs.readFileSync(join(folder, key)).equals(fs.readFileSync(join(tmp, key.slice(4)))),
      );
  assert.equal(Object.keys(files).filter((k) => k.endsWith(".png")).length, 108);
});
test("each unit needs both amounts, every exact direct case and an unambiguous measurement", async (t) => {
  const inputs = await convert(join(folder, "res"));
  const cells = findings(direct, scores, inputs);
  assert.deepEqual(cells, read(join(archive, "findings.json")));
  const offset = scores.filter((row) => row.property.startsWith("initialScrollOffset"));
  const prior = findings(direct, offset, inputs);
  assert.equal(Object.keys(prior).length, 22);
  for (const [name, value] of Object.entries(prior)) assert.equal(cells[name], value);
  const extra = Object.keys(cells).filter((name) => !Object.hasOwn(prior, name));
  assert.equal(extra.length, 10);
  for (const name of extra)
    assert.match(name, /^style\.scrollEdgeEffectLength=length:r?(ch|ex|cap|ic|lh)$/);
  assert.equal(Object.keys(cells).length, 32);
  const x = "style.initialScrollOffsetX=length:ch";
  assert.ok(cells[x]);
  assert.equal(findings(direct, scores.slice(1), inputs)[x], undefined);
  assert.equal(findings(direct, [...scores, scores[0]], inputs)[x], undefined);
  assert.deepEqual(
    findings(
      direct.filter((r) => r.z === 1),
      scores,
      inputs,
    ),
    {},
  );
  for (const key of ["basis", "value"] as const) {
    const bad = structuredClone(scores);
    const item = bad[0];
    assert.ok(!("error" in item));
    const first = item.scores[0];
    assert.ok(!("error" in first));
    first[key] += 1;
    assert.equal(findings(direct, bad, inputs)[x], undefined);
  }
  const tmp = fs.mkdtempSync(join(tmpdir(), "android-proofs-"));
  t.after(() => fs.rmSync(tmp, { recursive: true, force: true }));
  const file = join(tmp, "ledger.json");
  const old = readProofs();
  fs.writeFileSync(file, JSON.stringify(old));
  publish(file, cells);
  const next = readProofs(file);
  for (const [key, value] of Object.entries(old.cells))
    if (!key.startsWith("android-lengths ")) assert.equal(next.cells[key], value);
  assert.deepEqual(next.series, old.series);
  for (const [key, value] of Object.entries(old.hosts))
    if (key !== "android-lengths") assert.deepEqual(next.hosts[key], value);
});

test("each fade unit needs both amounts in each window and exact declaration deletion", async () => {
  const inputs = await convert(join(folder, "res"));
  const fade = "scrollEdgeEffectLength";
  const offsets = findings(
    direct,
    scores.filter((r) => r.property !== fade),
    inputs,
  );
  const cells = findings(direct, scores, inputs);
  const unit = "style.scrollEdgeEffectLength=length:rch";
  assert.ok(cells[unit]);
  const wanted = { ...cells };
  delete wanted[unit];
  for (const [i, row] of scores.entries()) {
    if (row.property !== fade) continue;
    assert.deepEqual(
      findings(
        direct,
        scores.filter((_, j) => j !== i),
        inputs,
      ),
      offsets,
    );
    for (const phase of ["original", "alternate"]) {
      const bad = structuredClone(scores);
      const trial = bad[i];
      assert.ok(!("error" in trial));
      const n = trial.scores.findIndex((v) => v.p === phase && v.unit === "rch");
      assert.ok(n >= 0);
      trial.scores.splice(n, 1);
      assert.deepEqual(findings(direct, bad, inputs), wanted);
    }
  }
  const changed = structuredClone(direct);
  const last = changed.find((r) => r.property === fade && r.w === 1440 && r.z === 2);
  assert.ok(last && "deleted" in last);
  last.deleted = 1;
  assert.deepEqual(findings(changed, scores, inputs), offsets);
});
