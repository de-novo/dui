// Shared TypeScript compiler discovery for every JavaScript adapter entry point.
// Identity comes only from the installed package manifest. npm alias names are data,
// never evidence that a package is the official compiler.
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const dependencyFields = ["dependencies", "devDependencies", "optionalDependencies"];
const stableSeven = /^7\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/;
const stableSix = /^6\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/;

export function stableTypeScriptSeven(version) {
  return typeof version === "string" && stableSeven.test(version);
}

export function stableTypeScriptSix(version) {
  return typeof version === "string" && stableSix.test(version);
}

function objectValue(value) {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}

function packagePathParts(name) {
  const parts = name.split("/");
  const validShape = name.startsWith("@") ? parts.length === 2 : parts.length === 1;
  if (!validShape) return null;
  if (
    parts.some(
      (part) =>
        !part ||
        part === "." ||
        part === ".." ||
        part.includes("\\") ||
        part.includes("\0") ||
        /[\s]/.test(part),
    )
  ) {
    return null;
  }
  return parts;
}

function* ancestorDirectories(start) {
  let current = resolve(start);
  for (;;) {
    yield current;
    const parent = dirname(current);
    if (parent === current) return;
    current = parent;
  }
}

function installedPackageDirectory(root, packageName) {
  const parts = packagePathParts(packageName);
  if (!parts) return { directory: null, invalidName: true };
  for (const base of ancestorDirectories(root)) {
    const directory = join(base, "node_modules", ...parts);
    try {
      if (readFileSync(join(directory, "package.json"), "utf8")) return { directory };
    } catch {
      // Try the next parent node_modules directory.
    }
  }
  return { directory: null, invalidName: false };
}

function readJson(file) {
  return JSON.parse(readFileSync(file, "utf8"));
}

function publicManifest(manifest) {
  const out = {
    name: manifest?.name,
    version: manifest?.version,
  };
  if (manifest && Object.prototype.hasOwnProperty.call(manifest, "exports")) {
    out.exports = manifest.exports;
  }
  if (manifest && Object.prototype.hasOwnProperty.call(manifest, "bin")) {
    out.bin = manifest.bin;
  }
  return out;
}

function evaluateCandidate(root, candidate) {
  const found = installedPackageDirectory(root, candidate.specifier);
  const evaluated = {
    ...candidate,
    directory: null,
    packageJson: null,
    manifest: null,
    name: null,
    version: null,
    stableTypeScript7: false,
    stableTypeScript6: false,
    status: "missing",
    reason: null,
  };
  if (found.invalidName) {
    evaluated.status = "rejected";
    evaluated.reason = `dependency name ${JSON.stringify(candidate.specifier)} is not a safe npm package name`;
    return evaluated;
  }
  if (!found.directory) {
    evaluated.reason = "no installed package directory found through Node resolution";
    return evaluated;
  }
  evaluated.directory = found.directory;
  evaluated.packageJson = join(found.directory, "package.json");
  let manifest;
  try {
    manifest = readJson(evaluated.packageJson);
  } catch (error) {
    evaluated.status = "rejected";
    evaluated.reason = `installed package manifest cannot be read: ${String(error)}`;
    return evaluated;
  }
  evaluated.manifest = publicManifest(manifest);
  evaluated.name = typeof manifest?.name === "string" ? manifest.name : null;
  evaluated.version = typeof manifest?.version === "string" ? manifest.version : null;
  if (evaluated.name !== "typescript") {
    // The officially published TypeScript 6 distribution wrapper is meant to be
    // installed as the `typescript` package, so its own manifest name is not
    // "typescript". It is never a TypeScript 7 candidate, but in the direct
    // package position it is a valid TypeScript 6 compatibility install. Identity
    // still comes only from the installed manifest, never from a dependency name.
    if (
      candidate.kind === "direct" &&
      evaluated.name === "@typescript/typescript6" &&
      stableTypeScriptSix(evaluated.version)
    ) {
      evaluated.typeScript6CompatibilityWrapper = true;
      evaluated.stableTypeScript6 = true;
      evaluated.status = "valid";
      return evaluated;
    }
    evaluated.status = "rejected";
    evaluated.reason = `installed package declares name ${JSON.stringify(evaluated.name)}, not "typescript"`;
    return evaluated;
  }
  evaluated.stableTypeScript7 = stableTypeScriptSeven(evaluated.version);
  evaluated.stableTypeScript6 = stableTypeScriptSix(evaluated.version);
  if (!evaluated.stableTypeScript7) {
    evaluated.status = "rejected";
    evaluated.reason = evaluated.version?.includes("-")
      ? `installed package version ${evaluated.version} is a prerelease, not a stable TypeScript 7.x release`
      : `installed package version ${evaluated.version ?? "unavailable"} is not a stable TypeScript 7.x release`;
    return evaluated;
  }
  evaluated.status = "valid";
  return evaluated;
}

function typeScriptAliasDeclarations(dependencyRoots) {
  const aliases = new Map();
  for (const dependencyRoot of dependencyRoots) {
    const manifestPath = join(dependencyRoot, "package.json");
    let manifest;
    try {
      manifest = readJson(manifestPath);
    } catch {
      continue;
    }
    if (!objectValue(manifest)) continue;
    for (const field of dependencyFields) {
      const dependencies = manifest[field];
      if (!objectValue(dependencies)) continue;
      for (const [specifier, spec] of Object.entries(dependencies)) {
        if (typeof spec !== "string" || !spec.startsWith("npm:typescript@") || aliases.has(specifier))
          continue;
        aliases.set(specifier, {
          kind: "alias",
          specifier,
          dependencySpec: spec,
          dependencyField: field,
          declaringManifest: manifestPath,
        });
      }
    }
  }
  return [...aliases.values()].sort((left, right) =>
    left.specifier < right.specifier ? -1 : Number(left.specifier > right.specifier),
  );
}

function candidateLabel(candidate) {
  const where = candidate.directory ?? "unresolved";
  if (candidate.kind === "alias") {
    return `candidate npm alias ${JSON.stringify(candidate.specifier)} at ${where}`;
  }
  return `candidate typescript at ${where}`;
}

function candidateDiagnostic(candidate) {
  if (candidate.status === "selected") return null;
  if (candidate.status === "ambiguous") {
    return `${candidateLabel(candidate)}: stable TypeScript ${candidate.version} is one of several valid candidates`;
  }
  if (candidate.typeScript6CompatibilityWrapper) {
    return `${candidateLabel(candidate)}: officially published TypeScript 6 compatibility install ${candidate.version} is not a stable TypeScript 7.x release`;
  }
  if (candidate.status === "valid") return null;
  return `${candidateLabel(candidate)}: ${candidate.reason ?? "rejected"}`;
}

function failureReason(prefix, candidates) {
  const details = candidates.map(candidateDiagnostic).filter(Boolean).join("; ");
  return details ? `${prefix}; ${details}` : prefix;
}

function finish(status, compiler, candidates, reason) {
  return {
    status,
    compiler,
    candidates,
    diagnostics: candidates.map(candidateDiagnostic).filter(Boolean),
    reason,
  };
}

// Resolve the project's official TypeScript compiler. A direct typescript installation
// that is itself stable 7.x wins. Otherwise only dependencies explicitly declared as
// npm aliases of typescript are considered, and their installed package manifest must
// still identify the package as typescript at a stable 7.x version.
export function discoverTypeScriptCompiler(root, options = {}) {
  const resolutionRoot = resolve(root);
  const roots = options.dependencyRoots?.length ? options.dependencyRoots : [resolutionRoot];
  const dependencyRoots = [...new Set(roots.map((dependencyRoot) => resolve(dependencyRoot)))];
  const direct = evaluateCandidate(resolutionRoot, {
    kind: "direct",
    specifier: "typescript",
    dependencySpec: null,
    dependencyField: null,
    declaringManifest: join(resolutionRoot, "package.json"),
  });
  if (direct.stableTypeScript7) {
    direct.status = "selected";
    direct.reason = null;
    return finish("selected", direct, [direct], null);
  }

  const candidates = [
    direct,
    ...typeScriptAliasDeclarations(dependencyRoots).map((candidate) =>
      evaluateCandidate(resolutionRoot, candidate),
    ),
  ];
  const validAliases = candidates.filter(
    (candidate) => candidate.kind === "alias" && candidate.stableTypeScript7,
  );
  if (validAliases.length === 1) {
    const selected = validAliases[0];
    selected.status = "selected";
    selected.reason = null;
    return finish("selected", selected, candidates, null);
  }
  if (validAliases.length > 1) {
    for (const candidate of validAliases) candidate.status = "ambiguous";
    return finish(
      "ambiguous",
      null,
      candidates,
      failureReason(
        "project has multiple official stable TypeScript 7.x compiler candidates; failing closed instead of choosing one",
        candidates,
      ),
    );
  }

  if (options.allowTypeScript6 === true && direct.stableTypeScript6) {
    direct.status = "selected";
    direct.reason = null;
    return finish("selected", direct, candidates, null);
  }
  const prefix =
    options.allowTypeScript6 === true
      ? "project requires official stable TypeScript 7.x, or a direct official stable TypeScript 6.x compatibility install"
      : "project requires official stable TypeScript 7.x";
  return finish("unavailable", null, candidates, failureReason(prefix, candidates));
}

export function compilerProvenance(compiler) {
  if (!compiler) return null;
  return {
    packageDirectory: compiler.directory,
    packageManifest: compiler.packageJson,
    packageName: compiler.name,
    packageVersion: compiler.version,
    resolution: compiler.kind === "alias" ? "npm-alias" : "typescript-package",
    dependencyName: compiler.specifier,
    dependencySpec: compiler.dependencySpec ?? null,
    dependencyField: compiler.dependencyField ?? null,
    declaringManifest: compiler.declaringManifest ?? null,
  };
}

export function createTypeScriptCompilerRequire(compiler) {
  if (!compiler?.directory) throw Error("TypeScript compiler package directory is unavailable");
  return createRequire(join(compiler.directory, "package.json"));
}

export function typeScriptApiSpecifier(exportsMap, part) {
  if (!exportsMap || typeof exportsMap !== "object") return null;
  if (Object.prototype.hasOwnProperty.call(exportsMap, `./${part}`)) return `typescript/${part}`;
  if (Object.prototype.hasOwnProperty.call(exportsMap, `./unstable/${part}`)) {
    return `typescript/unstable/${part}`;
  }
  return null;
}

export function typeScriptApiDisplayName(part, specifier) {
  return specifier ?? `typescript/${part} or typescript/unstable/${part}`;
}

export function resolveTypeScriptApi(compiler, part) {
  const specifier = typeScriptApiSpecifier(compiler?.manifest?.exports, part);
  if (!specifier) return { module: null, specifier: null, path: null, error: null };
  try {
    const path = createTypeScriptCompilerRequire(compiler).resolve(specifier);
    return { module: null, specifier, path, error: null };
  } catch (error) {
    return { module: null, specifier, path: null, error };
  }
}

export async function importTypeScriptApi(compiler, part) {
  const resolved = resolveTypeScriptApi(compiler, part);
  if (!resolved.path) return { ...resolved, module: null };
  try {
    return { ...resolved, module: await import(pathToFileURL(resolved.path).href) };
  } catch (error) {
    return { ...resolved, module: null, error };
  }
}
