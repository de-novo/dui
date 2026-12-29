import type { ProjectSession, Refresh } from "./project.mts";
// The compiler facts of whole files.
import { isAbsolute, relative } from "node:path";
import { browserFactsForFile } from "./browser-facts.mts";
import { root } from "./compiler.mjs";
import { resolveFileJsxSymbols } from "./jsx-symbols.mjs";
import {
  defaultExportResolution,
  isNodeModulesPath,
  moduleResolutionsForFile,
} from "./modules.mts";
import { clampPosition, conversionForText } from "./text.mjs";
import { typeCandidates } from "./type-only-regions.mts";

export type FileProbe = { file: string; path: string; recoverTypes: boolean };

function syntaxError(
  sf: any,
  bytesAt: Uint32Array,
  diagnostic: { pos: number; end: number; text?: string },
) {
  const start = clampPosition(diagnostic.pos, sf.text.length);
  const end = clampPosition(diagnostic.end, sf.text.length);
  const { line, character } = sf.getLineAndCharacterOfPosition(start);
  return {
    line: line + 1,
    column: character + 1,
    start: bytesAt[start],
    end: bytesAt[end],
    message: typeof diagnostic.text === "string" ? diagnostic.text : "TypeScript syntax error",
  };
}

function inspectFile(
  session: ProjectSession,
  item: FileProbe,
  jsxCaches: { symbols: Map<any, any>; modules: Map<any, any> },
) {
  const fileProject = item.path ? session.projectForFile(item.path) : undefined;
  const sf = fileProject?.program?.getSourceFile?.(item.path);
  if (!fileProject || !sf) return {};
  const { program, checker } = fileProject;
  const diagnostics = program.getSyntacticDiagnostics?.(item.path) ?? [];
  const syntaxOk = diagnostics.length === 0;
  const isJsxFile = /\.[cm]?[jt]sx$/i.test(sf.fileName ?? "");
  const needPositions = !syntaxOk || isJsxFile;
  const bytesAt = needPositions ? conversionForText(sf.text) : null;
  return {
    inProgram: true,
    syntaxOk,
    syntaxErrors: diagnostics.map((diagnostic: { pos: number; end: number; text?: string }) =>
      syntaxError(sf, bytesAt!, diagnostic),
    ),
    typeOnlyRegions: syntaxOk && item.recoverTypes ? typeCandidates(sf) : [],
    resolutions: moduleResolutionsForFile(fileProject, sf),
    defaultExport: defaultExportResolution(fileProject, sf),
    ...browserFactsForFile(sf, item.file, program, checker),
    jsxSymbols: isJsxFile
      ? resolveFileJsxSymbols(fileProject, sf, bytesAt, jsxCaches.symbols, jsxCaches.modules)
      : {},
  };
}

export function inspectFiles(session: ProjectSession, request: Refresh & { files: FileProbe[] }) {
  session.open(request);
  const items = request.files;
  session.openExtraFiles(items.map((item) => item.path).filter(Boolean));
  const jsxCaches = { symbols: new Map(), modules: new Map() };
  return items.map((item) => inspectFile(session, item, jsxCaches));
}

function projectRelativeFile(filePath: string) {
  if (typeof filePath !== "string" || !filePath) return undefined;
  const relativePath = relative(root, filePath);
  if (!relativePath || relativePath.startsWith("..") || isAbsolute(relativePath)) return undefined;
  return relativePath.replaceAll("\\", "/");
}

function programTypeScriptSource(open: any, name: string) {
  let sf;
  try {
    sf = open.program.getSourceFile(name);
  } catch {
    return undefined;
  }
  const filePath =
    typeof sf?.fileName === "string" ? sf.fileName : typeof name === "string" ? name : undefined;
  if (!filePath || sf?.isDeclarationFile || !/\.[cm]?tsx?$/i.test(filePath)) return undefined;
  if (isNodeModulesPath(filePath)) return undefined;
  let metadata;
  try {
    metadata =
      typeof open.program.getSourceFileMetadata === "function"
        ? open.program.getSourceFileMetadata(filePath)
        : undefined;
  } catch {
    metadata = undefined;
  }
  if (metadata?.isDefaultLibrary || metadata?.isFromExternalLibrary) return undefined;
  try {
    if (sf && open.program.isSourceFileFromExternalLibrary?.(sf)) return undefined;
  } catch {
    return undefined;
  }
  const relativeFile = projectRelativeFile(filePath);
  if (!relativeFile) return undefined;
  return { sf, filePath, relativeFile };
}

// Inspect the TypeScript source files selected by the project's own tsconfig program.
// Declaration files, default libraries, external packages and non-TypeScript component
// markup are not sources; framework ambient declarations still participate through the
// program's normal type resolution.
export function inspectProgramFiles(session: ProjectSession, request: Refresh) {
  const open = session.open(request);
  const rows = [];
  const seen = new Set();
  for (const name of open.program.getSourceFileNames?.() ?? []) {
    const item = programTypeScriptSource(open, name);
    if (!item || seen.has(item.relativeFile)) continue;
    seen.add(item.relativeFile);
    const browserFacts = browserFactsForFile(
      item.sf,
      item.relativeFile,
      open.program,
      open.checker,
    );
    rows.push({
      file: item.relativeFile,
      inProgram: true,
      resolutions: moduleResolutionsForFile(open, item.sf),
      sessionReads: browserFacts.sessionReads,
      sessionWrites: browserFacts.sessionWrites,
      fetchReads: browserFacts.fetchReads,
    });
  }
  rows.sort((left, right) => left.file.localeCompare(right.file));
  return rows;
}
