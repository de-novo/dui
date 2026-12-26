// One group must cover both viewports and densities on its own. Never pool
// the good halves of two different drawables.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs";
import { join } from "node:path";
import { repoRoot } from "../chrome-models.mjs";
import { requireHostGaps } from "../metric-lengths/ledger.mts";
import { units } from "../metric-lengths/proof.mts";
import { readProofs, writeHostProofs } from "../platform-proofs.mjs";
import { groups, phases, sizes, stem, type Group } from "./controls.mts";
import { specified, type Inputs } from "./model.mts";
import { exact, type Direct, type replay } from "./replay.mts";
export type Scores = Awaited<ReturnType<typeof replay>>;
export const host = "android-lengths";
export const source =
  "Android 17 layoutlib 17.1.1, scripts/platforms/android-host/src/dui/host/LengthWindows.java";
export const archive = join(repoRoot, ".github/pr-evidence/android-lengths");
export function fingerprints(dir: string) {
  const files: Record<string, string> = {};
  function add(key: string) {
    files[key] = createHash("sha256")
      .update(fs.readFileSync(join(dir, key)))
      .digest("hex");
  }
  for (const g of groups)
    for (const phase of phases) {
      const name = stem(g, phase);
      add("res/layout/" + name + ".xml");
      if (g.drawable) add("res/drawable/" + name + ".xml");
      for (const [w, h] of sizes)
        for (const z of [1, 2]) add("sdk/" + w + "x" + h + "/" + z + "/" + name + ".png");
    }
  return files;
}
function amount(inputs: Inputs, g: Group, phase: string) {
  const input = inputs.get(stem(g, phase));
  assert.ok(input);
  const length = specified(input.node, g.property);
  assert.equal(length.unit, "dp");
  assert.ok(typeof length.value === "number" && Number.isFinite(length.value));
  return length.value;
}
function proven(rows: Scores, g: Group, inputs: Inputs, unit: string) {
  const matched = rows.filter((s) => s.layout === g.layout && s.property === g.property);
  if (matched.length !== 4) return false;
  for (const [w, h] of sizes)
    for (const z of [1, 2]) {
      const found = matched.filter((s) => s.w === w && s.h === h && s.z === z);
      if (found.length !== 1) return false;
      const [row] = found;
      if (
        "error" in row ||
        row.changed.length !== 3 ||
        !row.changed.every((v) => Number.isSafeInteger(v) && v > 8)
      )
        return false;
      let basis;
      for (const phase of ["original", "alternate"]) {
        const equal = row.scores.filter((s) => s.unit === unit && s.p === phase);
        if (equal.length !== 1) return false;
        const [s] = equal;
        if ("error" in s || !Number.isFinite(s.basis) || s.basis <= 0) return false;
        if (basis !== undefined && basis !== s.basis) return false;
        basis = s.basis;
        const n = amount(inputs, g, phase);
        if (s.value !== (unit === "percent" ? 100 * n : n) / basis) return false;
      }
    }
  return true;
}
export function findings(direct: Direct, scores: Scores, inputs: Inputs) {
  const cells: Record<string, string> = {};
  for (const g of groups) {
    if (!exact(direct, g)) continue;
    const forms =
      g.property === "initialScrollOffsetX" || g.property === "initialScrollOffsetY"
        ? [...units, "percent"]
        : units;
    for (const unit of forms)
      if (proven(scores, g, inputs, unit)) {
        const cell = "style." + g.property + "=length:" + unit;
        cells[cell] ??=
          "same picture as the proven layout." +
          g.layout +
          " (light) with " +
          amount(inputs, g, "original") +
          " dp";
      }
  }
  requireHostGaps(Object.keys(cells));
  return cells;
}
export function publish(file: string, cells: Record<string, string>) {
  assert.ok(Object.keys(cells).length > 0);
  writeHostProofs(host, { host, source, options: ["--metric-lengths"] }, cells, file);
  fs.writeFileSync(file, JSON.stringify(readProofs(file), null, 2) + "\n");
}
