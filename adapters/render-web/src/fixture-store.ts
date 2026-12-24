// Where a cell's fixture lives. A cell is stored in one of two forms:
//
// - a file of its own: its model in `fixtures/cells/<cell>.json` and its capture spec in
//   `fixtures/specs/<cell>.json` (the form of the cells that already have those files), or
// - an entry of a cell set: `fixtures/cell-sets/<group>.<family>.json` holds the model and
//   spec of every other cell of one property family, such as all `style.border*` cells.
//
// A cell set keeps the pull request's file count low and stores the shared scaffolding of
// many cells in one blob; its entries are written compactly but one element per line, so a
// change to one cell reads as a change to a few lines of it.
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { adapterRoot, cellFileName, type Json } from "./cells.js";

export const CELLS_DIR = resolve(adapterRoot, "fixtures/cells");
export const SPECS_DIR = resolve(adapterRoot, "fixtures/specs");
export const CELL_SETS_DIR = resolve(adapterRoot, "fixtures/cell-sets");

/** A cell's model and capture spec. */
export type StoredCell = { model: Json; spec: Json };

/** The file name of the cell set a cell belongs to: its group and the first word of its name. */
export function cellSetName(cell: string): string {
  const name = cellFileName(cell).replace(/\.json$/, "");
  const subject = name.split("--")[0];
  const dot = subject.indexOf(".");
  const group = dot < 0 ? subject : subject.slice(0, dot);
  const rest = dot < 0 ? "" : subject.slice(dot + 1);
  const family = /^[a-z0-9]+/.exec(rest)?.[0] ?? rest;
  return `${family ? `${group}.${family}` : group}.json`;
}

/** The repository path a column row names as the cell's fixture. */
export function fixtureReference(cell: string, inSet: boolean): string {
  return inSet
    ? `adapters/render-web/fixtures/cell-sets/${cellSetName(cell)}#${cell}`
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
      if (cellSetName(cell) !== file) throw new Error(`${cell}: stored in ${file}, not its set`);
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

const WIDTH = 100;

/**
 * JSON with an array or object on one line when it fits in `WIDTH` columns and one element
 * per line otherwise. Deterministic, and parsed back by `JSON.parse` unchanged.
 */
export function compactJson(value: unknown, indent = ""): string {
  const flat = JSON.stringify(value);
  if (value === null || typeof value !== "object" || indent.length + flat.length <= WIDTH) {
    return flat;
  }
  const inner = `${indent}  `;
  // As `JSON.stringify` does: a missing array item is `null` and a missing member is left out.
  const items = Array.isArray(value)
    ? value.map((item) => inner + compactJson(item ?? null, inner))
    : Object.entries(value)
        .filter(([, item]) => item !== undefined)
        .map(([key, item]) => `${inner}${JSON.stringify(key)}: ${compactJson(item, inner)}`);
  const [open, close] = Array.isArray(value) ? ["[", "]"] : ["{", "}"];
  return items.length ? `${open}\n${items.join(",\n")}\n${indent}${close}` : `${open}${close}`;
}

/** The text of a cell set file. */
export function cellSetText(cells: Record<string, StoredCell>): string {
  return `${compactJson({ schemaVersion: 1, cells })}\n`;
}

/**
 * Writes the fixtures of one `generate` run. A cell that already has files of its own keeps
 * them; every other cell goes to its set. `finish` writes the sets and removes every fixture
 * file the run did not write.
 */
export class FixtureWriter {
  private readonly ownFiles = new Set<string>();
  private readonly sets = new Map<string, Record<string, StoredCell>>();
  private readonly storedInSets = cellSetEntries();

  constructor() {
    for (const dir of [CELLS_DIR, SPECS_DIR, CELL_SETS_DIR]) mkdirSync(dir, { recursive: true });
  }

  /** Stores one cell and returns the fixture reference its column row names. */
  write(cell: string, stored: StoredCell): string {
    const inSet = !hasOwnFiles(cell);
    if (!inSet && this.storedInSets.has(cell))
      throw new Error(`${cell}: stored both in its own files and in a cell set`);
    if (inSet) {
      const set = this.sets.get(cellSetName(cell)) ?? {};
      set[cell] = stored;
      this.sets.set(cellSetName(cell), set);
    } else {
      const file = cellFileName(cell);
      this.ownFiles.add(file);
      writeFileSync(resolve(CELLS_DIR, file), `${JSON.stringify(stored.model, null, 2)}\n`);
      writeFileSync(resolve(SPECS_DIR, file), `${JSON.stringify(stored.spec, null, 2)}\n`);
    }
    return fixtureReference(cell, inSet);
  }

  finish(): void {
    for (const [file, cells] of this.sets)
      writeFileSync(resolve(CELL_SETS_DIR, file), cellSetText(cells));
    prune(CELLS_DIR, this.ownFiles);
    prune(SPECS_DIR, this.ownFiles);
    prune(CELL_SETS_DIR, new Set(this.sets.keys()));
  }
}

function prune(dir: string, keep: Set<string>): void {
  for (const name of readdirSync(dir)) {
    if (name.endsWith(".json") && !keep.has(name)) rmSync(resolve(dir, name), { force: true });
  }
}
