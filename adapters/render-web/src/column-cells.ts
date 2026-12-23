/**
 * The cells of the next column. Cells the committed column has keep their order, so a change
 * of the model's word lists moves no rows; a new cell follows the one it is derived after.
 *
 * A committed cell that the model no longer yields is an error unless `dropped` names it: a
 * lost word list looks the same as a removed value, and only the caller knows which it is.
 */
export function columnCells<T extends { id: string }>(
  derived: T[],
  committed: string[],
  dropped: string[],
): T[] {
  const byId = new Map(derived.map((cell) => [cell.id, cell]));
  const gone = committed.filter((id) => !byId.has(id));
  const unnamed = gone.filter((id) => !dropped.includes(id));
  if (unnamed.length > 0) {
    throw new Error(
      `${unnamed.length} cells of the committed column are no longer derived; ` +
        `name each with --drop <cell> if the model lost it on purpose:\n${unnamed.join("\n")}`,
    );
  }
  const kept = dropped.filter((id) => !gone.includes(id));
  if (kept.length > 0) throw new Error(`--drop names cells that did not go: ${kept.join(", ")}`);

  const cells = committed.flatMap((id) => byId.get(id) ?? []);
  const known = new Set(committed);
  derived.forEach((cell, index) => {
    if (known.has(cell.id)) return;
    const before = index === 0 ? -1 : cells.indexOf(derived[index - 1]);
    cells.splice(before + 1, 0, cell);
  });
  return cells;
}
