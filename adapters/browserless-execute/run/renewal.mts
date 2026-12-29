// A document keeps every module it ever ran (HTML, module map), so each update that it applies stays
// in memory for good. Before the cap is reached, the page is opened afresh: that forgets them.
import { memoryEvidence } from "../host/memory.mts";
import { rules } from "../worker-rules.mts";

let openedWith: number | null = null;

/** Whether to open the page afresh now. New input interrupts a pending quiet period. */
export async function needsRenewal(spoke: () => Promise<void>): Promise<boolean> {
  const last = memoryEvidence()?.checkpoints.at(-1);
  if (!last) return false;
  openedWith ??= last.measuredBytes;
  const delay = rules.dui_renew_after_ms(openedWith, last.measuredBytes, last.capBytes);
  if (delay < 0) return false;
  if (delay === 0) return true;
  let timer: NodeJS.Timeout | undefined;
  const quiet = new Promise<true>((resolve) => {
    timer = setTimeout(resolve, delay, true);
  });
  const renew = await Promise.race([quiet, spoke().then(() => false)]);
  clearTimeout(timer);
  return renew;
}
