export declare function lookupOriginal(
  file: string,
  line: number,
  column: number,
): { file: string; line: number; column: number } | null;
export function ownFile(file: string): string | null;
