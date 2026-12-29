// Transfer live virtual-clock observations to the Rust worker rules.
import { putNumbers, rules } from "../worker-rules.mts";

export function restingChange(
  changes: readonly number[],
  settled: number,
  horizonMs: number,
): number | undefined {
  const time = rules.dui_rest(putNumbers(changes), settled, horizonMs);
  return Number.isFinite(time) ? time : undefined;
}
