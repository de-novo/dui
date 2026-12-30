// Reads the fixtures of the cells for the check. `model-validator/src/store.rs` writes them
// and describes the two forms a cell is stored in.
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { adapterRoot, cellFileName, type Json } from "./cells.js";

export const CELLS_DIR = resolve(adapterRoot, "fixtures/cells");
export const SPECS_DIR = resolve(adapterRoot, "fixtures/specs");
export const CELL_SETS_DIR = resolve(adapterRoot, "fixtures/cell-sets");

/** A cell's model and capture spec. */
export type StoredCell = { model: Json; spec: Json };

/** The repository path a column row names as the fixture of a cell stored in `set`, if any. */
export function fixtureReference(cell: string, set: string | undefined): string {
  return set
    ? `adapters/render-web/fixtures/cell-sets/${set}#${cell}`
    : `adapters/render-web/fixtures/cells/${cellFileName(cell)}`;
}

/** Whether the cell has a file of its own. A model without its spec, or the reverse, is an error. */
export function hasOwnFiles(cell: string): boolean {
  const file = cellFileName(cell);
  const model = existsSync(resolve(CELLS_DIR, file));
  const spec = existsSync(resolve(SPECS_DIR, file));
  if (model !== spec) throw new Error(`${cell}: fixture model and spec must both exist or neither`);
  return model;
}

/** Reads one cell set file. */
export function readCellSet(file: string): Record<string, StoredCell> {
  const set = JSON.parse(readFileSync(resolve(CELL_SETS_DIR, file), "utf8")) as Json;
  if (set.schemaVersion !== 1) throw new Error(`${file}: unknown cell set schema`);
  return set.cells as Record<string, StoredCell>;
}

/** Every cell held in a cell set, keyed by cell, with the set file it lives in. */
export function cellSetEntries(): Map<string, { file: string; stored: StoredCell }> {
  const entries = new Map<string, { file: string; stored: StoredCell }>();
  if (!existsSync(CELL_SETS_DIR)) return entries;
  for (const file of readdirSync(CELL_SETS_DIR)
    .filter((name) => name.endsWith(".json"))
    .sort()) {
    for (const [cell, stored] of Object.entries(readCellSet(file))) {
      if (entries.has(cell)) throw new Error(`${cell}: stored twice in the cell sets`);
      entries.set(cell, { file, stored });
    }
  }
  return entries;
}

/** Reads a cell in whichever form it is stored; a cell stored in both forms is an error. */
export function loadCell(cell: string, sets = cellSetEntries()): StoredCell & { inSet: boolean } {
  const own = hasOwnFiles(cell);
  const entry = sets.get(cell);
  if (own && entry) throw new Error(`${cell}: stored both in its own files and in ${entry.file}`);
  if (entry) return { ...entry.stored, inSet: true };
  if (!own) throw new Error(`${cell}: missing fixture`);
  const file = cellFileName(cell);
  const read = (dir: string) => JSON.parse(readFileSync(resolve(dir, file), "utf8")) as Json;
  return { model: read(CELLS_DIR), spec: read(SPECS_DIR), inSet: false };
}
