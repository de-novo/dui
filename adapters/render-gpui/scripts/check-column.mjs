#!/usr/bin/env node
// Validates the GPUI render column against rules/render/schema.json and the
// complete generated cell inventory. This check is intentionally independent
// of whether the current machine has enough disk space to build GPUI.

import fs from "node:fs";
import path from "node:path";
import Ajv2020 from "ajv/dist/2020.js";
import { generateCellIds, repoRoot } from "./cells.mjs";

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

const supported = column.cells.filter((entry) => entry.status === "supported");
console.log(
  `render column ok: ${expected.length} cells, ${supported.length} supported, ${expected.length - supported.length} unsupported`,
);
