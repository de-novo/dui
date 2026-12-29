// Enumerate existing web gaps only. A set is complete only if every edge
// restored both amounts, with a visibly different omission at every view.
import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import { read, sizes } from "../../../adapters/render-gpui/scripts/metric-lengths/flutter.mts";
import { requireHostGaps } from "../../../adapters/render-gpui/scripts/metric-lengths/ledger.mts";
import { direct, edges, property } from "./inputs.mts";

const web = read(fileURLToPath(new URL("../../../rules/render/web.json", import.meta.url)));
export const cells: string[] = web.cells
  .filter(
    (row: { cell: string; reason?: string }) =>
      row.cell.startsWith("style." + property + "=") && row.reason === "no-official-renderer-proof",
  )
  .map((row: { cell: string }) => row.cell);
assert.equal(cells.length, 35);
assert.ok(cells.includes(direct));
requireHostGaps(cells);

export type Score = {
  view: string;
  side: string;
  cell: string;
  amount: number;
  omission: number;
  alternate: number;
  equal: boolean;
};

export function classify(scores: Score[]) {
  const expected = new Set<string>();
  for (const [w, h] of sizes)
    for (const scale of [1, 2])
      for (const side of edges)
        for (const amount of [14, -18])
          for (const cell of cells)
            expected.add([w + "x" + h + "-" + scale, side, amount, cell].join("/"));
  const failed = new Set<string>();
  for (const { view, side, amount, cell, omission, alternate, equal } of scores) {
    assert.ok(
      expected.delete([view, side, amount, cell].join("/")),
      "duplicate or foreign comparison",
    );
    assert.ok(
      [omission, alternate].every((n) => Number.isSafeInteger(n) && n > 8),
      "ineffective control",
    );
    if (equal !== true) failed.add(cell);
  }
  assert.equal(expected.size, 0, "missing comparison");
  assert.ok(!failed.has(direct), "missing direct offset");
  return Object.fromEntries(
    cells
      .filter((cell) => !failed.has(cell))
      .map((cell) => [
        cell,
        cell === direct
          ? "shown in top-given (light, detached custom UIKit Background, application triangle, directly set signed offset)"
          : "same picture as the proven top-given (light, detached custom UIKit Background, application triangle, directly set signed offset) with 14 dp",
      ]),
  );
}
