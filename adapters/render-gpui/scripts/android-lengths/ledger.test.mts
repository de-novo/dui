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
  assert.equal(Object.keys(cells).length, 22);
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
