import assert from "node:assert/strict";
import fs from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { repoRoot } from "../chrome-models.mjs";
import { findings } from "./findings.mts";

const archive = join(repoRoot, ".github/pr-evidence/android-shapes");
function withArchive(check: (dir: string) => void) {
  const dir = fs.mkdtempSync(join(tmpdir(), "shape-inputs-"));
  try {
    for (const input of ["results.json", "variants.json", "resets.json"])
      fs.copyFileSync(join(archive, input), join(dir, input));
    check(dir);
  } finally {
    fs.rmSync(dir, { recursive: true });
  }
}
test("all local shape tables reproduce from saved observations", () =>
  withArchive((dir) => {
    findings(dir);
    for (const file of ["candidates.tsv", "reset-controls.tsv", "findings.json", "host.tsv"])
      assert.deepEqual(
        fs.readFileSync(join(dir, file)),
        fs.readFileSync(join(archive, file)),
        file,
      );
  }));

test("a missing density, repeated control or mismatched basis cannot pass on the other arms", () =>
  withArchive((dir) => {
    const file = join(dir, "variants.json");
    const rows = JSON.parse(fs.readFileSync(file, "utf8"));
    fs.writeFileSync(file, JSON.stringify(rows.slice(1)));
    assert.throws(() => findings(dir), assert.AssertionError);
    fs.writeFileSync(file, JSON.stringify([rows[1], ...rows.slice(1)]));
    assert.throws(() => findings(dir), assert.AssertionError);
    const cell = "style.overflowClipRadius=length:cap";
    const row = rows.find(
      (r: { name: string; form: string }) => r.name === "clip_two" && r.form === "length:cap",
    );
    assert.ok(row.basis > 0);
    row.basis += 1;
    fs.writeFileSync(file, JSON.stringify(rows));
    findings(dir);
    const prior = JSON.parse(fs.readFileSync(join(archive, "findings.json"), "utf8"));
    assert.ok(cell in prior);
    delete prior[cell];
    assert.deepEqual(JSON.parse(fs.readFileSync(join(dir, "findings.json"), "utf8")), prior);
  }));
