// The proof is confined to the captured Material constructor and its two
// author widths. Keep raw EditableText removal and layer probes independent.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs";
import { join, resolve } from "node:path";
import { adapterRoot, option, repoRoot } from "../chrome-models.mjs";
import { read, sizes } from "../metric-lengths/flutter.mts";
import { units } from "../metric-lengths/proof.mts";
import { optionPath } from "../option-path.mts";
import { proofsPath, readProofs, writeHostProofs } from "../platform-proofs.mjs";
import { examples } from "./fields.mts";
import { replay } from "./run.mts";

export const archive = join(repoRoot, ".github/pr-evidence/flutter-caret-proof");
const host = "flutter-caret";
const fixture = join(repoRoot, "rules/controls/measured/flutter-caret.v1.json");
export function inputs(dir: string) {
  const files: Record<string, string> = {};
  for (const [w, h] of sizes)
    for (const z of [1, 2])
      for (const example of examples)
        for (const suffix of [".json", ".geometry.json", ".png"]) {
          const key = w + "x" + h + "/" + z + "/" + example + suffix;
          files[key] = createHash("sha256")
            .update(fs.readFileSync(join(dir, key)))
            .digest("hex");
        }
  return files;
}
export type Scores = Awaited<ReturnType<typeof replay>>;
export function findings(scores: Scores) {
  const results: Record<string, string> = {};
  assert.equal(scores.length, sizes.length * 2);
  for (const [w, h] of sizes)
    for (const z of [1, 2]) {
      const group = scores.filter((r) => r.w === w && r.h === h && r.z === z);
      assert.equal(group.length, 1, "missing or duplicate viewport");
      const { visible, rows } = group[0];
      assert.equal(visible.length, 3);
      assert.ok(
        visible.every((n) => Number.isSafeInteger(n) && n > 8),
        "invisible width change",
      );
      assert.equal(rows.length, 2);
      for (const [index, values] of rows.entries()) {
        assert.deepEqual(
          values.map((v) => v.unit),
          units,
        );
        for (const { unit, basis, value } of values) {
          assert.ok(Number.isFinite(basis) && basis > 0);
          assert.equal(value, [6, 10][index] / basis);
          assert.equal(basis, rows[0].find((v) => v.unit === unit)?.basis);
          results["style.caretWidth=length:" + unit] =
            "same picture as the proven material.TextField.empty-10 (light) with 10 dp";
        }
      }
    }
  return results;
}
export async function checkCaret() {
  assert.ok(!process.argv.includes("--filter"), "requires the complete caret matrix");
  const source = optionPath("--host-data", join(archive, "sdk"));
  const record = read(fixture);
  assert.deepEqual(inputs(source), record.inputs, "changed SDK inputs");
  const base = optionPath("--out", "target/flutter-caret");
  fs.mkdirSync(base, { recursive: true });
  const out = fs.mkdtempSync(join(base, "proof-"));
  console.log("Flutter caret proof directory", out);
  process.env.DUI_DRAW_FONTS = join(adapterRoot, "fonts");
  process.env.DUI_DRAW_BOXES = "1";
  process.env.DUI_DRAW_FONT_UNITS = "1";
  const scores = await replay(source, out);
  assert.deepEqual(scores, read(join(archive, "scores.json")), "changed cursor measurements");
  const cells = findings(scores);
  const web = read(join(repoRoot, "rules/render/web.json"));
  for (const cell of Object.keys(cells))
    assert.ok(
      web.cells.some(
        (r: { cell: string; reason?: string }) =>
          r.cell === cell && r.reason === "no-official-renderer-proof",
      ),
      cell,
    );
  if (process.argv.includes("--proofs")) {
    const path = option("--proofs");
    const file = path && !path.startsWith("--") ? resolve(path) : proofsPath;
    writeHostProofs(
      host,
      { host, source: record.source, options: ["--metric-lengths"] },
      cells,
      file,
    );
    fs.writeFileSync(file, JSON.stringify(readProofs(file), null, 2) + "\n");
  }
}
