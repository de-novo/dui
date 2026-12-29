// Node boundary for recorded drawing calls used in surrounding-fact proofs.
export function convertDrawing(
  facts: { platform: string; path: string; value: unknown }[],
  size: { width: number; height: number; source?: string },
): { commands: unknown[] };
