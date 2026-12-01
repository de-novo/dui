#!/usr/bin/env node
// Validates adapter fixture models against the merged source-model schema.

import fs from "node:fs";
import path from "node:path";
import Ajv2020 from "ajv/dist/2020.js";
import { repoRoot } from "./cells.mjs";

const adapterRoot = path.resolve(repoRoot, "adapters/render-gpui");
const schema = JSON.parse(
  fs.readFileSync(path.join(repoRoot, "schemas/source-model.v1.schema.json"), "utf8"),
);
const ajv = new Ajv2020({ strict: false, allErrors: true });
const validate = ajv.compile(schema);
const fixtures = fs
  .readdirSync(path.join(adapterRoot, "fixtures"))
  .filter((name) => name.endsWith(".json"))
  .sort();
let failed = false;
for (const fixture of fixtures) {
  const file = path.join(adapterRoot, "fixtures", fixture);
  const valid = validate(JSON.parse(fs.readFileSync(file, "utf8")));
  if (!valid) {
    failed = true;
    console.error(`${fixture}: schema validation failed`);
    console.error(validate.errors);
  } else {
    console.log(`${fixture}: schema valid`);
  }
}
if (failed) process.exit(1);
