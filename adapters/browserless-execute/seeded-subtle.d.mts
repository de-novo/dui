import type { webcrypto } from "node:crypto";
export function seededSubtle(
  subtle: webcrypto.SubtleCrypto,
  next: () => number,
  note: (name: string) => void,
): object;
