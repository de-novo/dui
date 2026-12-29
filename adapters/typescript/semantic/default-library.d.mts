export function declarationIsDefaultLibrary(program: unknown, declaration: unknown): boolean;
export function isDefaultLibraryMember(
  program: unknown,
  symbol: unknown,
  read: { owner?: string; members: string[] },
): boolean;
export function symbolAt(checker: unknown, node: unknown): unknown;
export function symbolKey(symbol: unknown): unknown;
export function defaultLibraryGlobal(
  program: unknown,
  checker: unknown,
  expression: unknown,
): string | undefined;
