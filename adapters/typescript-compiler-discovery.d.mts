export interface TypeScriptCompilerCandidate {
  kind: "direct" | "alias";
  specifier: string;
  dependencySpec: string | null;
  dependencyField: string | null;
  declaringManifest: string | null;
  directory: string | null;
  packageJson: string | null;
  manifest: {
    name?: unknown;
    version?: unknown;
    exports?: unknown;
    bin?: unknown;
  } | null;
  name: string | null;
  version: string | null;
  stableTypeScript7: boolean;
  stableTypeScript6: boolean;
  typeScript6CompatibilityWrapper?: boolean;
  status: "missing" | "rejected" | "valid" | "selected" | "ambiguous";
  reason: string | null;
}

export interface TypeScriptCompilerDiscovery {
  status: "selected" | "unavailable" | "ambiguous";
  compiler: TypeScriptCompilerCandidate | null;
  candidates: TypeScriptCompilerCandidate[];
  diagnostics: string[];
  reason: string | null;
}

export interface TypeScriptCompilerProvenance {
  packageDirectory: string | null;
  packageManifest: string | null;
  packageName: string | null;
  packageVersion: string | null;
  resolution: "npm-alias" | "typescript-package";
  dependencyName: string;
  dependencySpec: string | null;
  dependencyField: string | null;
  declaringManifest: string | null;
}

export function stableTypeScriptSeven(version: unknown): boolean;
export function stableTypeScriptSix(version: unknown): boolean;
export function discoverTypeScriptCompiler(
  root: string,
  options?: { allowTypeScript6?: boolean; dependencyRoots?: string[] },
): TypeScriptCompilerDiscovery;
export function compilerProvenance(
  compiler: TypeScriptCompilerCandidate | null,
): TypeScriptCompilerProvenance | null;
export function createTypeScriptCompilerRequire(compiler: TypeScriptCompilerCandidate): NodeRequire;
export function typeScriptApiSpecifier(exportsMap: unknown, part: string): string | null;
export function typeScriptApiDisplayName(part: string, specifier: string | null): string;
export function resolveTypeScriptApi(
  compiler: TypeScriptCompilerCandidate,
  part: string,
): {
  module: null;
  specifier: string | null;
  path: string | null;
  error: unknown;
};
export function importTypeScriptApi(
  compiler: TypeScriptCompilerCandidate,
  part: string,
): Promise<{
  module: unknown;
  specifier: string | null;
  path: string | null;
  error: unknown;
}>;
