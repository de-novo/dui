// A new replay may expose another host failure, but cannot silently drop
// or duplicate a verified row. Publish no shared registry from this script.
import assert from "node:assert/strict";
import { complete, allGroups, missing, screens } from "./controls.mjs";
export function coverage({ rows, failures, scores }, web, registry) {
  const controls = allGroups();
  const candidate = controls.flatMap((g) => g.forms.map((f) => "style." + g.property + "=" + f));
  const properties = new Set(controls.map((g) => "style." + g.property));
  const allowed = web.cells
    .filter(
      (r) => r.reason === "no-official-renderer-proof" && properties.has(r.cell.split("=")[0]),
    )
    .map((r) => r.cell);
  for (const cell of candidate) assert.ok(allowed.includes(cell), cell);
  const needed = new Set();
  for (const [w, h] of screens)
    for (const s of [1, 2])
      for (const g of controls) {
        const prefix = [w, h, s, g.property, g.series].join("/");
        needed.add(prefix);
      }
  const key = (x) => [x.width, x.height, x.scale, x.property, x.series].join("/");
  const passed = new Set();
  for (const score of scores) {
    assert.ok(needed.delete(key(score)), "duplicate control");
    assert.equal(score.changes.length, 2);
    assert.equal(score.hostChanges.length, 2);
    for (const n of [score.omission, ...score.changes, ...score.hostChanges])
      assert.ok(Number.isInteger(n) && n > 8, "no effect");
    passed.add(key(score));
  }
  for (const failure of failures) {
    assert.ok(failure.reason);
    if (!failure.form) needed.delete(key(failure));
  }
  assert.equal(needed.size, 0, "unreported control");
  for (const row of rows) {
    assert.ok(passed.has(key(row)), "unverified control");
    assert.ok(Number.isFinite(row.basis) && row.basis > 0);
    assert.equal(row.values.length, 2);
    assert.notDeepEqual(row.values[0], row.values[1]);
    assert.ok(candidate.includes(row.cell) && row.cell.startsWith("style." + row.property + "="));
  }
  const cells = complete(rows);
  const gaps = missing(cells, registry.cells);
  return {
    cells,
    gaps,
    remaining: missing(allowed, registry.cells).filter((c) => !cells.includes(c)),
  };
}
