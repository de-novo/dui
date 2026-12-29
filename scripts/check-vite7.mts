// The two parsers and the instrumentation are JavaScript modules. The Rust `vite7` case compiles
// them, chooses the inputs and compares the results.
import assert from "node:assert/strict";
import { readFileSync, realpathSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

type Parser = { close?: () => void };
type ParserModule = {
  createAstParser(options: { vite: object; app: string; root: string }): Promise<Parser>;
};
type InstrumentModule = { instrument(text: string, facts: unknown[], parser: Parser): string };

const [adapters, app, factsFile] = process.argv.slice(2);
assert.ok(adapters && app && factsFile, "expected compiled adapters, an app and its facts");
const load = (file: string) => import(pathToFileURL(file).href);
const { createAstParser } = (await load(join(adapters, "vite/parser.mjs"))) as ParserModule;
const { instrument } = (await load(join(adapters, "vite/instrument.mjs"))) as InstrumentModule;
const vite = (await load(
  realpathSync("fixtures/toggle/node_modules/vite/dist/node/index.js"),
)) as object;

const facts = JSON.parse(readFileSync(factsFile, "utf8")) as unknown[];
const source = readFileSync(join(app, "main.tsx"), "utf8");
const vite8 = await createAstParser({ vite, app, root: app });
const vite7 = await createAstParser({ vite: {}, app, root: app });
let invalid = "";
try {
  instrument("const broken = (((;", facts, vite7);
} catch (error) {
  invalid = String(error);
}
console.log(
  JSON.stringify({
    vite8: instrument(source, facts, vite8),
    vite7: instrument(source, facts, vite7),
    invalid,
  }),
);
vite8.close?.();
vite7.close?.();
