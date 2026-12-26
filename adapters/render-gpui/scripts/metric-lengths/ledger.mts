// Keep opt-in metric proofs independent of ordinary host comparison runs.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { repoRoot } from "../chrome-models.mjs";
import { readProofs, writeHostProofs } from "../platform-proofs.mjs";
import { groups } from "./groups.mts";
import { units } from "./proof.mts";
import { read, sizes } from "./flutter.mts";

export const host = "flutter-styles";
export const key = host + "@metrics";

export type Score = {
  width: number;
  height: number;
  scale: number;
  cell: string;
  basis: number;
  value: number;
  changed: number;
  omission: number;
  difference: number;
  finding: string;
};

export function summarize(
  rows: Score[],
  selected: { picture: string; controls: object }[] = groups,
  theme: "light" | "dark" = "dark",
) {
  const needed = new Map<string, string>();
  for (const [w, h] of sizes)
    for (const scale of [1, 2])
      for (const group of selected)
        for (const property of Object.keys(group.controls))
          for (const unit of units) {
            needed.set(
              [w, h, scale, "style." + property + "=length:" + unit].join("/"),
              group.picture,
            );
          }
  const cells: Record<string, string> = {};
  for (const {
    width,
    height,
    scale,
    cell,
    finding,
    omission,
    difference,
    basis,
    value,
    changed,
  } of rows) {
    const name = [width, height, scale, cell].join("/");
    const picture = needed.get(name);
    assert.ok(needed.delete(name), "unexpected or duplicate case");
    assert.ok(omission > 8 && difference > 8);
    assert.ok(Number.isFinite(basis) && basis > 0);
    assert.ok(
      Number.isFinite(value) &&
        value !== 0 &&
        Number.isFinite(changed) &&
        changed !== 0 &&
        changed !== value,
    );
    assert.ok(
      finding.startsWith("same picture as the proven " + picture + " (" + theme + ") with "),
    );
    if (cells[cell]) assert.equal(finding, cells[cell]);
    cells[cell] = finding;
  }
  assert.equal(needed.size, 0, "incomplete proof");
  return cells;
}

export function requireHostGaps(cells: string[]) {
  const web = read(join(repoRoot, "rules/render/web.json"));
  const allowed = new Set(
    web.cells
      .filter(
        (r: { status: string; reason?: string }) =>
          r.status === "unsupported" && r.reason === "no-official-renderer-proof",
      )
      .map((r: { cell: string }) => r.cell),
  );
  for (const cell of cells) assert.ok(allowed.has(cell), "not a host evidence gap: " + cell);
}

export function eligible(findings: Record<string, string>, selected: { controls: object }[]) {
  requireHostGaps(Object.keys(findings));
  for (const finding of Object.values(findings))
    assert.match(finding, /^same picture as the proven /);
  const required = selected.flatMap(({ controls }) =>
    Object.keys(controls).flatMap((property) =>
      units.map((unit) => "style." + property + "=length:" + unit),
    ),
  );
  assert.deepEqual(
    Object.keys(findings).sort(),
    required.sort(),
    "incomplete or foreign metric set",
  );
}

export function publish(file: string, findings: Record<string, string>) {
  eligible(findings, groups);
  const { source } = readProofs().hosts[host];
  writeHostProofs(key, { host, source, options: ["--metric-lengths"] }, findings, file);
  // Match the canonical pretty-printed column generator output.
  fs.writeFileSync(file, JSON.stringify(readProofs(file), null, 2) + "\n");
}
