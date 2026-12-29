// The TypeScript 7 compiler installed in the project: which package it is, what it can do, and its
// enumerations. Nothing here runs project code.
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import {
  importTypeScriptApi,
  typeScriptApiDisplayName,
} from "../../typescript-compiler-discovery.mjs";

const [rootArgument, tsconfigArgument] = process.argv.slice(2);
if (!rootArgument) {
  process.stderr.write("semantic-service requires a project root\n");
  process.exit(2);
}
export const root = resolve(rootArgument);
export const tsconfig = resolve(root, tsconfigArgument || "tsconfig.json");

function prototypeMethodPresent(prototype, name) {
  for (let current = prototype; current; current = Object.getPrototypeOf(current)) {
    const descriptor = Object.getOwnPropertyDescriptor(current, name);
    if (descriptor) return typeof descriptor.value === "function" || typeof descriptor.get === "function";
  }
  return false;
}

const compilerSelection = JSON.parse(readFileSync(process.argv[5], "utf8"));
const emptyExport = { module: null, specifier: null };
const syncExport = compilerSelection
  ? await importTypeScriptApi(compilerSelection, "sync")
  : emptyExport;
const astExport = compilerSelection
  ? await importTypeScriptApi(compilerSelection, "ast")
  : emptyExport;
export const sync = syncExport.module;
export const ast = astExport.module;
const syncExportName = typeScriptApiDisplayName("sync", syncExport.specifier);
const astExportName = typeScriptApiDisplayName("ast", astExport.specifier);

// Inspect descriptors without invoking lazy getters on the prototype.
export function probe(methods) {
  return {
    selected: Boolean(compilerSelection),
    syncExportName,
    astExportName,
    api: Boolean(sync?.API),
    syntax: Boolean(ast?.SyntaxKind),
    methods: methods.map(([owner, name]) => prototypeMethodPresent(sync?.[owner]?.prototype, name)),
  };
}

export const { SymbolFlags, TypeFlags, SignatureKind } = sync ?? {};
export const SyntaxKind = ast?.SyntaxKind;
export const NodeFlags = ast?.NodeFlags;
