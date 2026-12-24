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
export const capabilities = [];
const apiPrototype = sync?.API?.prototype;
const hasCreateSnapshot = prototypeMethodPresent(apiPrototype, "createSnapshot");
const hasUpdateSnapshot = prototypeMethodPresent(apiPrototype, "updateSnapshot");
const snapshotCapability = hasCreateSnapshot
  ? "API.createSnapshot"
  : hasUpdateSnapshot
    ? "API.updateSnapshot"
    : "API.createSnapshot or API.updateSnapshot";
const checkerPrototype = sync?.Checker?.prototype;
const programPrototype = sync?.Program?.prototype;
const missing = [];
for (const [name, present] of [
  [syncExportName, Boolean(sync?.API)],
  [snapshotCapability, hasCreateSnapshot || hasUpdateSnapshot],
  ["Checker.getTypeAtPosition", prototypeMethodPresent(checkerPrototype, "getTypeAtPosition")],
  ["Checker.getTypeOfSymbol", prototypeMethodPresent(checkerPrototype, "getTypeOfSymbol")],
  ["Checker.typeToString", prototypeMethodPresent(checkerPrototype, "typeToString")],
  ["Checker.getPropertiesOfType", prototypeMethodPresent(checkerPrototype, "getPropertiesOfType")],
  ["Checker.getIndexInfosOfType", prototypeMethodPresent(checkerPrototype, "getIndexInfosOfType")],
  ["Checker.getSignaturesOfType", prototypeMethodPresent(checkerPrototype, "getSignaturesOfType")],
  ["Checker.isArrayType", prototypeMethodPresent(checkerPrototype, "isArrayType")],
  ["Checker.getTypeArguments", prototypeMethodPresent(checkerPrototype, "getTypeArguments")],
  [astExportName, Boolean(ast?.SyntaxKind)],
  ["Program.getSourceFile", prototypeMethodPresent(programPrototype, "getSourceFile")],
  ["Program.getSourceFileNames", prototypeMethodPresent(programPrototype, "getSourceFileNames")],
  ["Program.getSyntacticDiagnostics", prototypeMethodPresent(programPrototype, "getSyntacticDiagnostics")],
  ["Checker.getSymbolAtLocation", prototypeMethodPresent(checkerPrototype, "getSymbolAtLocation")],
  ["Checker.getAliasedSymbol", prototypeMethodPresent(checkerPrototype, "getAliasedSymbol")],
  ["Checker.isUnknownSymbol", prototypeMethodPresent(checkerPrototype, "isUnknownSymbol")],
  ["Checker.getExportsOfModule", prototypeMethodPresent(checkerPrototype, "getExportsOfModule")],
  [
    "Checker.getImmediateAliasedSymbol",
    prototypeMethodPresent(checkerPrototype, "getImmediateAliasedSymbol"),
  ],
]) {
  (present ? capabilities : missing).push(name);
}

function problem() {
  if (compilerDiscovery.status !== "selected" || !compilerSelection) {
    return (
      compilerDiscovery.reason ??
      `project requires official stable TypeScript 7.x; found ${version || "unavailable"}`
    );
  }
  return missing.length ? `installed TypeScript does not expose ${missing.join(", ")}` : null;
}

/** Why this compiler cannot answer, or null. */
export const compilerProblem = problem();

export const { SymbolFlags, TypeFlags, SignatureKind } = sync ?? {};
export const SyntaxKind = ast?.SyntaxKind;
export const NodeFlags = ast?.NodeFlags;
