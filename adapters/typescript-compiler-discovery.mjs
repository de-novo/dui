// Rust supplies a validated package directory and public subpaths. Only
// Node resolves conditional exports and imports the live compiler modules.
import { createRequire } from "node:module";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

export function createTypeScriptCompilerRequire(compiler) {
  if (!compiler?.directory) throw Error("TypeScript compiler package directory is unavailable");
  return createRequire(join(compiler.directory, "package.json"));
}

export function typeScriptApiDisplayName(part, specifier) {
  return specifier ?? `typescript/${part} or typescript/unstable/${part}`;
}

export function resolveTypeScriptApi(compiler, part) {
  const specifier = compiler.api[part];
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
