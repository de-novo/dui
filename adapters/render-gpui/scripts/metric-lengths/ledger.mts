// Keep opt-in metric proofs independent of ordinary host comparison runs.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { repoRoot } from "../chrome-models.mjs";
import { readProofs, writeHostProofs } from "../platform-proofs.mjs";
import { groups } from "./groups.mts";
import { units } from "./proof.mts";
import { read } from "./flutter.mts";

export const host = "flutter-styles";
export const key = host + "@metrics";

export function publish(file: string, findings: Record<string, string>) {
  const web = read(join(repoRoot, "rules/render/web.json"));
  const allowed = new Set(
    web.cells
      .filter((r: { reason?: string }) => r.reason === "no-official-renderer-proof")
      .map((r: { cell: string }) => r.cell),
  );
  for (const [cell, finding] of Object.entries(findings)) {
    assert.ok(allowed.has(cell), "not a host evidence gap: " + cell);
    assert.match(finding, /^same picture as the proven /);
  }
  const required = groups.flatMap(({ controls }) =>
    Object.keys(controls).flatMap((property) =>
      units.map((unit) => "style." + property + "=length:" + unit),
    ),
  );
  assert.deepEqual(
    Object.keys(findings).sort(),
    required.sort(),
    "incomplete or foreign metric set",
  );
  const { source } = readProofs().hosts[host];
  writeHostProofs(key, { host, source, options: ["--metric-lengths"] }, findings, file);
  // Match the canonical pretty-printed column generator output.
  fs.writeFileSync(file, JSON.stringify(readProofs(file), null, 2) + "\n");
}
