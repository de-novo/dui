// Ajv's strict schema compiler is a Node API. The Rust caller owns the cases and verdicts.
import { readFileSync } from "node:fs";
import { createInterface } from "node:readline";
import { Ajv2020 } from "ajv/dist/2020.js";

const path = process.argv[2];
if (!path) throw new Error("expected a schema path");
const ajv = new Ajv2020({
  strict: !process.argv.includes("--relaxed"),
  strictRequired: false,
  allErrors: true,
});
const root = ajv.compile(JSON.parse(readFileSync(path, "utf8")));
for await (const line of createInterface({ input: process.stdin })) {
  const { schema, value } = JSON.parse(line);
  const validate = schema ? ajv.getSchema(schema) : root;
  if (!validate) throw new Error(`missing schema ${schema}`);
  console.log(JSON.stringify(validate(value) ? null : ajv.errorsText(validate.errors)));
}
