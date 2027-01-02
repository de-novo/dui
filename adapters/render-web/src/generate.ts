// Draws the cells of the plan on stdin and writes one line for each: its model and its
// capture spec. The Rust generator (`model-validator generate`) makes the
// plan and stores the lines.
import { readFileSync } from "node:fs";
import type { Cell, Json, PropertyAcceptance } from "./cells.js";
import { buildSpecialCell, PERCENT_WITHOUT_BASE } from "./special.js";
import { buildStyleCell } from "./generate/style-cell.js";

const plan = JSON.parse(readFileSync(0, "utf8")) as {
  cells: Cell[];
  acceptance: Record<string, PropertyAcceptance>;
};
const acceptance = new Map(Object.entries(plan.acceptance));

function build(cell: Cell): Json | undefined {
  const style =
    cell.group === "style" && !PERCENT_WITHOUT_BASE.test(cell.id)
      ? buildStyleCell(cell, acceptance)
      : undefined;
  if (style) return style;
  return buildSpecialCell(cell);
}

for (const cell of plan.cells) {
  const built = build(cell);
  if (!built) throw new Error(`${cell.id}: no scene draws the cell`);
  const { model, spec } = built;
  process.stdout.write(`${JSON.stringify({ cell: cell.id, model, spec })}\n`);
}
