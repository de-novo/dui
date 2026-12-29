export interface TypeScriptCompilerCandidate {
  directory: string;
  version: string;
  api: { sync: string | null; ast: string | null };
}

export function createTypeScriptCompilerRequire(compiler: TypeScriptCompilerCandidate): NodeRequire;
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
