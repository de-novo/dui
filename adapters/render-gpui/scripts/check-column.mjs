#!/usr/bin/env node
// Validates the GPUI render column against rules/render/schema.json and the
// complete generated cell inventory, and checks that every row is the one the web
// column and the committed picture verdicts give. It draws nothing.

import fs from "node:fs";
import path from "node:path";
import Ajv2020 from "ajv/dist/2020.js";
import { generateCellIds, repoRoot } from "./cells.mjs";
import { columnCells } from "./column-cells.mjs";
import { readVerdicts } from "./picture-verdicts.mjs";
import { readProofs } from "./platform-proofs.mjs";

const schema = JSON.parse(fs.readFileSync(path.join(repoRoot, "rules/render/schema.json"), "utf8"));
const columnPath = path.join(repoRoot, "rules/render/gpui.json");
const column = JSON.parse(fs.readFileSync(columnPath, "utf8"));

const ajv = new Ajv2020({ strict: false, allErrors: true });
const validate = ajv.compile(schema);
if (!validate(column)) {
  console.error(`column schema validation failed for ${columnPath}`);
  console.error(validate.errors);
  process.exit(1);
}

if (column.platform !== "gpui") {
  console.error(`expected platform gpui, got ${column.platform}`);
  process.exit(1);
}

const expected = generateCellIds();
const actual = column.cells.map((entry) => entry.cell);
const duplicate = actual.filter((cell, index) => actual.indexOf(cell) !== index);
const missing = expected.filter((cell) => !actual.includes(cell));
const extra = actual.filter((cell) => !expected.includes(cell));
if (duplicate.length || missing.length || extra.length) {
  console.error("cell inventory mismatch");
  console.error(
    JSON.stringify(
      {
        duplicates: [...new Set(duplicate)],
        missing,
        extra,
        expectedCount: expected.length,
        actualCount: actual.length,
      },
      null,
      2,
    ),
  );
  process.exit(1);
}

const web = JSON.parse(fs.readFileSync(path.join(repoRoot, "rules/render/web.json"), "utf8"));
const derived = new Map(columnCells(expected, web, readVerdicts(), readProofs()).map((row) => [row.cell, row]));
const stale = column.cells.filter(
  (row) => JSON.stringify(row) !== JSON.stringify(derived.get(row.cell)),
);
if (stale.length) {
  console.error(
    `${stale.length} rows differ from the picture verdicts; run generate-column.mjs, e.g. ${stale[0].cell}`,
  );
  process.exit(1);
}

const supported = column.cells.filter((entry) => entry.status === "supported");
console.log(
  `render column ok: ${expected.length} cells, ${supported.length} supported, ${expected.length - supported.length} unsupported`,
);
