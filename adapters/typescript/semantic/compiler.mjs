// The TypeScript 7 compiler installed in the project: which package it is, what it can do, and its
// enumerations. Nothing here runs project code.
import { resolve } from "node:path";
import {
  compilerProvenance,
  discoverTypeScriptCompiler,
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

const compilerDiscovery = discoverTypeScriptCompiler(root);
const compilerSelection = compilerDiscovery.compiler;
export const version = compilerSelection?.version;
export const compilerEvidence = compilerProvenance(compilerSelection);
export const discoveryEvidence = {
  status: compilerDiscovery.status,
  reason: compilerDiscovery.reason,
  diagnostics: compilerDiscovery.diagnostics,
  candidates: compilerDiscovery.candidates.map((candidate) => ({
    kind: candidate.kind,
    specifier: candidate.specifier,
    dependencySpec: candidate.dependencySpec,
    dependencyField: candidate.dependencyField,
    directory: candidate.directory,
    name: candidate.name,
    version: candidate.version,
    status: candidate.status,
    reason: candidate.reason,
  })),
};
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
