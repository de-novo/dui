// Where the imports and the default export of a file lead.
import { SymbolFlags, SyntaxKind } from "./compiler.mjs";

const programFileNamesCache = new WeakMap();

export function isNodeModulesPath(filePath) {
  return (
    typeof filePath === "string" &&
    (filePath.includes("/node_modules/") || filePath.includes("\\node_modules\\"))
  );
}

export function packageNameFromExternalPath(filePath) {
  if (typeof filePath !== "string") return null;
  const normalized = filePath.replaceAll("\\", "/");
  const marker = "/node_modules/";
  const at = normalized.lastIndexOf(marker);
  if (at < 0) return null;
  const rest = normalized.slice(at + marker.length);
  const parts = rest.split("/").filter(Boolean);
  if (!parts.length) return null;
  if (parts[0].startsWith("@")) {
    return parts.length >= 2 ? `${parts[0]}/${parts[1]}` : null;
  }
  return parts[0];
}

function lookupProgramFileName(program, canonicalPath) {
  let byLower = programFileNamesCache.get(program);
  if (!byLower) {
    byLower = new Map();
    for (const fileName of program.getSourceFileNames?.() ?? []) {
      byLower.set(fileName.toLowerCase(), fileName);
    }
    programFileNamesCache.set(program, byLower);
  }
  return byLower.get(canonicalPath.toLowerCase());
}

export function matchesCompilerPaths(compilerOptions, specifier) {
  const paths = compilerOptions?.paths;
  if (!paths || typeof paths !== "object") return false;
  for (const pattern of Object.keys(paths)) {
    const star = pattern.indexOf("*");
    if (star >= 0) {
      const prefix = pattern.slice(0, star);
      const suffix = pattern.slice(star + 1);
      if (
        specifier.length >= prefix.length + suffix.length &&
        specifier.startsWith(prefix) &&
        specifier.endsWith(suffix)
      ) {
        return true;
      }
    } else if (pattern === specifier) {
      return true;
    }
  }
  return false;
}

function resolutionPriority(status) {
  if (status === "file") return 3;
  if (status === "ambient") return 2;
  return 1;
}

export function defaultExportResolution(fileProject, sf) {
  const checker = fileProject?.checker;
  if (
    !checker ||
    typeof checker.getSymbolAtLocation !== "function" ||
    typeof checker.getExportsOfModule !== "function" ||
    typeof checker.getAliasedSymbol !== "function" ||
    typeof checker.isUnknownSymbol !== "function"
  ) {
    return undefined;
  }
  try {
    const moduleSymbol = checker.getSymbolAtLocation(sf);
    if (!moduleSymbol) return undefined;
    const exported = checker
      .getExportsOfModule(moduleSymbol)
      .find((symbol) => symbol.name === "default");
    if (!exported) return { status: "missing" };
    let target = exported;
    if (SymbolFlags && exported.flags & SymbolFlags.Alias) {
      target = checker.getAliasedSymbol(exported);
    }
    if (checker.isUnknownSymbol(target)) {
      return {
        status: "unresolved",
        reason: "the default export alias could not be resolved by the compiler",
      };
    }
    const handle = target.valueDeclaration ?? target.declarations?.[0];
    if (!handle || typeof handle.path !== "string") {
      return { status: "unresolved", reason: "the default export has no value declaration" };
    }
    const node = typeof handle.resolve === "function" ? handle.resolve(fileProject) : undefined;
    const declaredName = typeof node?.name?.text === "string" ? node.name.text : undefined;
    const name = target.name === "default" ? (declaredName ?? "default") : target.name;
    const resolvedSf = fileProject.program.getSourceFile(handle.path);
    const path =
      resolvedSf?.fileName ?? lookupProgramFileName(fileProject.program, handle.path) ?? handle.path;
    return {
      status: "resolved",
      path,
      name,
      kind: SyntaxKind[handle.kind] ?? String(handle.kind),
    };
  } catch (error) {
    return {
      status: "unresolved",
      reason: `compiler default-export resolution failed: ${String(error)}`,
    };
  }
}

export function moduleResolutionsForFile(fileProject, sf) {
  const imports = sf.imports ?? [];
  const symbols =
    imports.length > 0 && typeof fileProject.checker?.getSymbolAtLocation === "function"
      ? fileProject.checker.getSymbolAtLocation(imports)
      : [];
  const resolutions = {};
  for (let index = 0; index < imports.length; index += 1) {
    const imp = imports[index];
    const spec = imp?.text;
    if (typeof spec !== "string" || !spec) continue;
    const sym = symbols[index];
    const decl = sym?.valueDeclaration ?? sym?.declarations?.[0];
    let entry;
    if (decl && decl.kind === SyntaxKind.SourceFile) {
      const resolvedSf = fileProject.program.getSourceFile(decl.path);
      const resolvedPath =
        resolvedSf?.fileName ?? lookupProgramFileName(fileProject.program, decl.path) ?? decl.path;
      const isDeclaration =
        typeof resolvedSf?.isDeclarationFile === "boolean"
          ? resolvedSf.isDeclarationFile
          : /\.(d\.mts|d\.cts|d\.ts)$/i.test(resolvedPath);
      const isExternalLibrary = resolvedSf
        ? Boolean(fileProject.program.isSourceFileFromExternalLibrary?.(resolvedSf))
        : resolvedPath.includes("/node_modules/") || resolvedPath.includes("\\node_modules\\");
      entry = {
        status: "file",
        path: resolvedPath,
        isDeclaration,
        isExternalLibrary,
      };
    } else if (decl && decl.kind === SyntaxKind.ModuleDeclaration) {
      entry = { status: "ambient" };
    } else {
      entry = {
        status: "unresolved",
        matchesPaths: matchesCompilerPaths(fileProject.compilerOptions, spec),
      };
    }
    const existing = resolutions[spec];
    if (!existing || resolutionPriority(entry.status) > resolutionPriority(existing.status)) {
      resolutions[spec] = entry;
    }
  }
  return resolutions;
}
