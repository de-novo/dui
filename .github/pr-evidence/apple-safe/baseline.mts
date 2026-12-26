// Check the exact preceding line, independently of later additions to the ledger.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";

const base = "437c5503b31851c401b915590fb0ea807eb870e5";
function pinned(name: string, sha: string) {
  const file = "adapters/render-gpui/fixtures/" + name + "-verdicts.json";
  const original = execFileSync("git", ["show", base + ":" + file], {
    maxBuffer: 64 * 1024 * 1024,
  });
  assert.equal(createHash("sha256").update(original).digest("hex"), sha);
  if (process.argv.includes("--unchanged")) assert.ok(readFileSync(file).equals(original), file);
  return JSON.parse(original.toString("utf8"));
}
const data = pinned("platform", "8124451288ead78281971d2d9976ccaef6345acb727ccd6cf7a98e22de304d8d");
pinned("picture", "a14b8a9f7bf9915d352bfb34c52422e6a49814504c92d56cc0d560ab066a758e");
for (const [key, size] of [
  ["hosts", 43],
  ["cells", 2487],
  ["series", 246],
] as const) {
  assert.equal(Object.keys(data[key]).length, size);
  console.log(size, key);
}

// Count candidates against that exact parent. Never mutate the registry.
type Cell = { cell: string; reason?: string; status: string };
const prior: { cells: Cell[] } = JSON.parse(
  execFileSync("git", ["show", base + ":rules/render/gpui.json"], {
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  }),
);
const byCell = new Map(prior.cells.map((row) => [row.cell, row]));
const coverage = new Map<string, Set<string>>();
for (const table of ["effects", "metrics"]) {
  const rows = readFileSync(new URL(table + ".tsv", import.meta.url), "utf8")
    .trimEnd()
    .split("\n");
  for (const row of rows.slice(1)) {
    const [view, key, form] = row.split("\t");
    const cell =
      table === "effects" ? form : "style.placementMargin" + key.split("-")[0] + "=length:" + form;
    const views = coverage.get(cell) ?? new Set<string>();
    coverage.set(cell, views.add(view));
  }
}
const partial: string[] = [];
const counts = { existing: 0, safe: 0, placement: 0, margin: 0 };
for (const [cell, views] of coverage) {
  const rule = byCell.get(cell);
  assert.ok(rule, cell);
  if (views.size !== 8) partial.push(cell);
  else if (rule.status === "supported") counts.existing++;
  else {
    assert.equal(rule.reason, "no-official-renderer-proof");
    if (cell.startsWith("style.safeAreaInsets=")) counts.safe++;
    else if (cell.startsWith("style.anchorPlacement=")) counts.placement++;
    else {
      assert.ok(cell.startsWith("style.placementMargin"));
      counts.margin++;
    }
  }
}
assert.deepEqual(partial.sort(), ["style.safeAreaInsets=end", "style.safeAreaInsets=start"]);
assert.deepEqual(counts, { existing: 5, safe: 7, placement: 3, margin: 40 });
console.log("Full coverage against the pinned parent", counts);
