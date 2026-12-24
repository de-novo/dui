import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { findingReason } from "./cell-rows/findings.js";
import { isPendingRow } from "./cell-rows/pending.js";
import { withoutProofCellReason, withoutProofReason } from "./cell-rows/without-proof.js";
import { deriveCells, repoRoot, type Cell, type Json, type PropertyAcceptance } from "./cells.js";
import { chromeExecutable } from "./chrome.js";
import { columnCells } from "./column-cells.js";
import { FixtureWriter } from "./fixture-store.js";
import { buildSpecialCell, PERCENT_WITHOUT_BASE } from "./special.js";
import { buildStyleCell, mappingFor } from "./generate/style-cell.js";

function chromeVersion(): string {
  try {
    return execFileSync(chromeExecutable(), ["--version"], { encoding: "utf8" })
      .trim()
      .replace(/^Google Chrome /, "");
  } catch {
    return "unknown";
  }
}

function environment(): string {
  const arch = execFileSync("uname", ["-m"], { encoding: "utf8" }).trim();
  const platform =
    process.platform === "darwin"
      ? `macOS ${execFileSync("sw_vers", ["-productVersion"], { encoding: "utf8" }).trim()}`
      : `${execFileSync("uname", ["-s"], { encoding: "utf8" }).trim()} ${execFileSync("uname", ["-r"], { encoding: "utf8" }).trim()}`;
  return `${platform} ${arch}; Chrome headless PNG capture at device scale factor 1; fixture font scale ${1.5}; viewports 390x844 and 1440x920`;
}

function sourceModelCommit(): string {
  for (const ref of ["origin/main", "HEAD"]) {
    try {
      return execFileSync("git", ["rev-parse", ref], {
        cwd: repoRoot,
        encoding: "utf8",
      }).trim();
    } catch {
      continue;
    }
  }
  throw new Error("unable to resolve git commit for sourceModelCommit");
}

/** Why a cell is unsupported, if it is, and whether it gets no fixture at all. */
function cellClassifier(acceptance: Map<string, PropertyAcceptance>): {
  unsupportedReason: (cell: Cell) => string | undefined;
  skipsFixture: (cell: Cell) => boolean;
} {
  const isInvalidInherit = (cell: Cell): boolean =>
    cell.value?.kind === "inherit" && !acceptance.get(cell.property ?? "")?.inherit;
  // The web adapter does not emit color-scheme yet, so its cells report
  // not-implemented instead of drawing fixtures the renderer ignores.
  const unimplementedProperties = new Set<string>();
  const isUnimplementedStyle = (cell: Cell): boolean =>
    cell.group === "style" &&
    cell.value?.kind !== "unresolved" &&
    unimplementedProperties.has(cell.property ?? "");
  const multicolWithoutOfficialProof = new Set(["style.columnFill=balance-all"]);
  // Properties without a CSS counterpart or a visible drawing (src/cell-rows/without-proof.ts).
  const isWithoutProof = (cell: Cell): boolean =>
    cell.group === "style" &&
    cell.value?.kind !== "unresolved" &&
    (withoutProofReason(cell.property ?? "") !== undefined ||
      withoutProofCellReason(cell.id) !== undefined);
  // Properties whose tables are still to be written (src/cell-rows/pending.ts).
  const isPending = (cell: Cell): boolean =>
    cell.group === "style" &&
    cell.value?.kind !== "unresolved" &&
    isPendingRow(cell.property ?? "");
  const unsupportedReason = (cell: Cell): string | undefined => {
    if (isWithoutProof(cell)) return "no-official-renderer-proof";
    if (isPending(cell)) return "not-implemented";
    if (PERCENT_WITHOUT_BASE.test(cell.id)) return "placeholder-only";
    if (findingReason(cell.id)) return "assertion-failed";
    if (multicolWithoutOfficialProof.has(cell.id)) return "no-official-renderer-proof";
    if (isInvalidInherit(cell)) return "no-official-renderer-proof";
    if (isUnimplementedStyle(cell)) return "not-implemented";
    if (cell.value?.kind === "unresolved") return "placeholder-only";
    return undefined;
  };
  const skipsFixture = (cell: Cell): boolean =>
    isInvalidInherit(cell) ||
    isUnimplementedStyle(cell) ||
    isWithoutProof(cell) ||
    isPending(cell) ||
    multicolWithoutOfficialProof.has(cell.id);
  return { unsupportedReason, skipsFixture };
}

/** The values of every `--drop <cell>` of the call. */
function droppedCells(args: string[]): string[] {
  return args.flatMap((arg, index) => (args[index - 1] === "--drop" ? [arg] : []));
}

function main(): void {
  const refreshMetadata = process.argv.includes("--refresh-metadata");
  const columnPath = resolve(repoRoot, "rules/render/web.json");
  const committed = existsSync(columnPath)
    ? (JSON.parse(readFileSync(columnPath, "utf8")) as Json)
    : undefined;
  const derived = deriveCells();
  const cells = columnCells(
    derived.cells,
    (committed?.cells ?? []).map((row: Json) => row.cell),
    droppedCells(process.argv),
  );
  // The contrast of a keyword cell is the first other keyword, so the order counts here too.
  const place = new Map(cells.map((cell, index) => [cell.id, index]));
  for (const [property, { keywords }] of derived.acceptance) {
    // Its cells are listed by hand in cells.ts, in another order than its words.
    if (property === "whiteSpace") continue;
    const placeOf = (word: string): number => place.get(`style.${property}=${word}`) ?? 0;
    keywords.sort((one, other) => placeOf(one) - placeOf(other));
  }
  const fixtures = new FixtureWriter();
  const rows: Json[] = [];
  let generated = 0;
  const { unsupportedReason, skipsFixture } = cellClassifier(derived.acceptance);
  for (const cell of cells) {
    const reason = unsupportedReason(cell);
    const skipFixture = skipsFixture(cell);
    const styleBuilt =
      !skipFixture && cell.group === "style" && !PERCENT_WITHOUT_BASE.test(cell.id)
        ? buildStyleCell(cell, derived.acceptance)
        : undefined;
    const specialBuilt = styleBuilt || skipFixture ? undefined : buildSpecialCell(cell);
    const built = styleBuilt ?? specialBuilt;
    if (!built) {
      rows.push({
        cell: cell.id,
        status: "unsupported",
        reason: reason ?? "not-implemented",
      });
      continue;
    }
    const fixture = fixtures.write(cell.id, { model: built.model, spec: built.spec });
    const proof = {
      mapping: styleBuilt ? mappingFor(cell.property ?? cell.id) : specialBuilt?.mapping,
      fixture,
      check: `npm --prefix adapters/render-web run check -- --cell ${cell.id}`,
    };
    rows.push(
      reason
        ? { cell: cell.id, status: "unsupported", reason, ...proof }
        : { cell: cell.id, status: "supported", ...proof },
    );
    generated += 1;
  }
  fixtures.finish();
  const existing = refreshMetadata ? undefined : committed;
  const renderer = existing?.renderer ?? {
    name: "Google Chrome",
    version: chromeVersion(),
    environment: environment(),
  };
  const commit =
    typeof existing?.sourceModelCommit === "string"
      ? existing.sourceModelCommit
      : sourceModelCommit();
  const column = {
    schemaVersion: 1,
    platform: "web",
    renderer,
    sourceModelCommit: commit,
    cells: rows,
  };
  mkdirSync(resolve(repoRoot, "rules/render"), { recursive: true });
  writeFileSync(columnPath, `${JSON.stringify(column, null, 2)}\n`);
  console.log(
    JSON.stringify({
      cells: cells.length,
      generated,
      unsupported: rows.filter((row) => row.status === "unsupported").length,
    }),
  );
}

main();
