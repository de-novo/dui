// Platform check for the Windows renderer columns and fixtures. It deliberately derives
// the expected cell list again instead of trusting either column file.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readdirSync, readFileSync } from "node:fs";
import { join, relative, resolve } from "node:path";
import { Ajv2020 } from "ajv/dist/2020.js";
// @ts-expect-error Node executes .mts directly; the repo-wide adapter build does not enable allowImportingTsExtensions.
import { deriveCellsFromRepo } from "./derive-cells.mts";

const root = resolve(import.meta.dirname, "../../..");
const adapterRoot = join(root, "adapters/render-windows");
const readJson = (path: string): unknown => JSON.parse(readFileSync(path, "utf8"));

const renderSchemaPath = join(root, "rules/render/schema.json");
const renderSchemaText = readFileSync(renderSchemaPath, "utf8");
assert.equal(
  createHash("sha256").update(renderSchemaText).digest("hex"),
  "45cd832dc7ff1c7bd36778901a64d0a9610173fa9a83b013d87509f62dcee90e",
  "rules/render/schema.json is not the byte-for-byte shared column schema",
);

const ajv = new Ajv2020({ allErrors: true, strict: true, strictRequired: false });
const validateColumn = ajv.compile(JSON.parse(renderSchemaText) as object);
const validateSourceModel = ajv.compile(
  readJson(join(root, "schemas/source-model.v1.schema.json")) as object,
);

const derivation = deriveCellsFromRepo(root);
assert.equal(new Set(derivation.cells).size, derivation.cells.length, "duplicate derived cell");

interface ColumnCell {
  cell: string;
  status: "supported" | "unsupported";
  reason?: string;
}

interface ColumnFile {
  platform: string;
  cells: ColumnCell[];
}

const summaries: Record<string, unknown> = {};
for (const platform of ["windows-winui", "windows-wpf"]) {
  const path = join(root, "rules/render", `${platform}.json`);
  const column = JSON.parse(readFileSync(path, "utf8")) as ColumnFile;
  assert.equal(
    validateColumn(column),
    true,
    `${platform}: ${ajv.errorsText(validateColumn.errors, { separator: "\n" })}`,
  );
  assert.equal(column.platform, platform);
  const actualCells = column.cells.map((cell) => cell.cell);
  assert.equal(
    new Set(actualCells).size,
    actualCells.length,
    `${platform}: duplicate cell in column`,
  );
  assert.deepEqual(
    actualCells,
    derivation.cells,
    `${platform}: column does not exactly match the schema + validate.rs cell derivation`,
  );
  const groups: Record<string, { supported: number; unsupported: number }> = {};
  for (const cell of column.cells) {
    const group = cell.cell.startsWith("style.")
      ? "style"
      : cell.cell.startsWith("when.")
        ? "when"
        : cell.cell.startsWith("role.")
          ? "role"
          : cell.cell.startsWith("motion.")
            ? "motion"
            : "node";
    groups[group] ??= { supported: 0, unsupported: 0 };
    groups[group][cell.status] += 1;
  }
  summaries[platform] = {
    cells: column.cells.length,
    supported: column.cells.filter((cell) => cell.status === "supported").length,
    unsupported: column.cells.filter((cell) => cell.status === "unsupported").length,
    groups,
  };
}

const fixtureDir = join(adapterRoot, "fixtures");
const fixtures = readdirSync(fixtureDir)
  .filter((name) => name.endsWith(".json"))
  .sort()
  .map((name) => join(fixtureDir, name));
assert.ok(fixtures.length > 0, "adapters/render-windows/fixtures must not be empty");
for (const fixture of fixtures) {
  const model = JSON.parse(readFileSync(fixture, "utf8")) as unknown;
  assert.equal(
    validateSourceModel(model),
    true,
    `${relative(root, fixture)}: ${ajv.errorsText(validateSourceModel.errors, { separator: "\n" })}`,
  );
}

execFileSync(
  "cargo",
  [
    "run",
    "--locked",
    "--quiet",
    "--manifest-path",
    join(adapterRoot, "tools/model-validator/Cargo.toml"),
    "--",
    ...fixtures,
  ],
  { cwd: root, stdio: ["ignore", "inherit", "inherit"] },
);

console.log(JSON.stringify({ ok: true, fixtures: fixtures.length, ...summaries }));
