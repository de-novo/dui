// Only the installed project's sync and AST modules supply runtime values.
export const root: string;
export const version: string | null | undefined;
export const compilerEvidence:
  | import("../../typescript-compiler-discovery.mjs").TypeScriptCompilerProvenance
  | null;
export const discoveryEvidence: unknown;
export const sync: { API: new (options: { cwd: string }) => unknown };
export const capabilities: string[];
export const compilerProblem: string | null;
export const TypeFlags: typeof import("typescript/sync").TypeFlags;
export const SyntaxKind: typeof import("typescript/ast").SyntaxKind;
export const SymbolFlags: typeof import("typescript/sync").SymbolFlags;
export const tsconfig: string;
export const ast: typeof import("typescript/ast");
export const SignatureKind: typeof import("typescript/sync").SignatureKind;
export const NodeFlags: typeof import("typescript/ast").NodeFlags;
