// A document keeps every module it ever ran (HTML, module map), so each update that it applies stays
// in memory for good. Before the cap is reached, the page is opened afresh: that forgets them.
import { memoryEvidence } from "../host/memory.mjs";

// Shares of the room that opening the page left. Of the room and not of the cap: a page that is large
// from the start would else be opened again and again.
const RENEW_WHEN_QUIET = 0.5;
const RENEW_AT_ONCE = 0.75;
const QUIET_MS = 2000;

let openedWith: number | null = null;

/** The share of the room that is used up since the page was opened, after the last collection. */
function usedRoom(): number {
  const last = memoryEvidence()?.checkpoints.at(-1);
  if (!last) return 0;
  openedWith ??= last.measuredBytes;
  const room = last.capBytes - openedWith;
  return room > 0 ? (last.measuredBytes - openedWith) / room : 0;
}

/** Whether to open the page afresh now. A page that is only half full waits for a quiet moment, up to `spoke`. */
export async function needsRenewal(spoke: () => Promise<void>): Promise<boolean> {
  const used = usedRoom();
  if (used < RENEW_WHEN_QUIET) return false;
  if (used >= RENEW_AT_ONCE) return true;
  let timer: NodeJS.Timeout | undefined;
  const quiet = new Promise<true>((resolve) => {
    timer = setTimeout(resolve, QUIET_MS, true);
  });
  const renew = await Promise.race([quiet, spoke().then(() => false)]);
  clearTimeout(timer);
  return renew;
}
