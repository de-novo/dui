// The two scenes have independent direct comparisons. Only complete
// comparisons at both sizes and scales may update their own host ledger.
import assert from "node:assert/strict";
import fs from "node:fs";
import { createHash } from "node:crypto";
import { join } from "node:path";
import { repoRoot } from "../chrome-models.mjs";
import { readProofs, writeHostProofs } from "../platform-proofs.mjs";
import { read, sizes } from "../metric-lengths/flutter.mts";
import { cases } from "./controls.mts";
import { exact, type Measurement } from "./measure.mts";
import { forms } from "./variants.mts";
import type { redraw } from "./redraw.mts";

export const host = "flutter-focus";
export const archive = join(repoRoot, ".github/pr-evidence/flutter-focus-controls");
const fixture = join(repoRoot, "rules/controls/measured/flutter-focus.v1.json");
export const verified = [cases[0], cases[4]] as const;
export type Score = Awaited<ReturnType<typeof redraw>>[number];

export function fingerprints(source: string) {
  const inputs: Record<string, string> = {};
  for (const [w, h] of sizes) {
    const dir = w + "x" + h + "/controls/";
    const names = new Set(cases.flatMap(([, given, off, other]) => [given, off, other]));
    for (const name of names)
      for (const suffix of [".json", ".boxes.json", "-1.png", "-2.png"]) {
        const file = dir + name + suffix;
        inputs[file] = createHash("sha256")
          .update(fs.readFileSync(join(source, file)))
          .digest("hex");
      }
  }
  return inputs;
}
export function verifyInputs(source: string) {
  const record = read(fixture);
  assert.deepEqual(record.inputs, fingerprints(source), "Flutter scene, box or picture changed");
  assert.deepEqual(record.cases, cases);
}

export function findings(
  direct: Measurement[],
  scores: Score[],
  selected: readonly (typeof verified)[number][] = verified,
) {
  const expected = new Set<string>();
  for (const [w, h] of sizes)
    for (const z of [1, 2])
      for (const [property, name] of selected) {
        const matching = direct.filter(
          (r) =>
            r.width === w &&
            r.height === h &&
            r.scale === z &&
            r.property === property &&
            r.given === name,
        );
        assert.equal(matching.length, 1, "missing or duplicate direct control");
        assert.ok(exact(matching[0]), "inexact Flutter comparison");
        for (const f of forms(property)) expected.add([w, h, z, property, name, f].join("/"));
      }
  const cells: Record<string, string> = {};
  for (const row of scores) {
    const { property, name, width, height, scale, form, basis, amount, other } = row;
    assert.ok(
      expected.delete([width, height, scale, property, name, form].join("/")),
      "duplicate or unexpected replay",
    );
    const lens = property === "lensFocusOffsetX";
    const original = lens ? 40 : 14;
    if (/^length:r?(ch|ex|lh|cap|ic)$/.test(form)) {
      assert.ok(typeof basis === "number" && Number.isFinite(basis) && basis > 0);
      assert.equal(amount, original / basis);
      assert.equal(other, (lens ? -40 : 18) / basis);
    }
    const prefix = "style." + property + "=";
    if (lens) cells[prefix + "length:dp"] = "shown in " + name + " (dark)";
    cells[prefix + form] =
      "same picture as the proven " + name + " (dark) with " + original + " dp";
  }
  assert.equal(expected.size, 0, "incomplete Flutter replay");
  return cells;
}

export function publish(file: string, direct: Measurement[], scores: Score[]) {
  assert.deepEqual(direct, read(join(archive, "direct.json")));
  assert.deepEqual(scores, read(join(archive, "scores.json")), "changed conversion evidence");
  const cells = findings(direct, scores);
  const allowed = new Set(
    read(join(repoRoot, "rules/render/web.json"))
      .cells.filter((r: { reason: string }) => r.reason === "no-official-renderer-proof")
      .map((r: { cell: string }) => r.cell),
  );
  for (const cell of Object.keys(cells)) assert.ok(allowed.has(cell), cell);
  const { source } = read(fixture);
  writeHostProofs(host, { host, source, options: ["--metric-lengths"] }, cells, file);
  fs.writeFileSync(file, JSON.stringify(readProofs(file), null, 2) + "\n");
}
