export const adapterRoot: string;
export const repoRoot: string;
export function option(name: string, fallback?: string): string | undefined;
export function drawInDui(list: string, options?: { plainGlyphs?: boolean }): Promise<void>;
