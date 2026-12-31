// What a server says to a page that has just connected belongs to the page that a browser shows: a
// page can wait for it before its framework takes over. The page takes it in before its first result.
import { followMode } from "../host/options.mts";
import { wallClockNow } from "../host/wall-clock.mts";
import {
  connections,
  hasEvents,
  hasOnlyRefusals,
  serverGreets,
  takeServerEvents,
} from "../network/live-connections.mts";
import { servedInputs, type ServedInput } from "../network/served-inputs.mts";
import { noteStyleInputChange } from "../time/instant-host.mts";
import { allowAnimationsAgain } from "../time/opacity.mts";
import { settleAgain } from "../time/time-states.mts";
import { forgetReload, nextDocument } from "./navigation.mts";
import { settleDocument, type Progress } from "./replay-observations.mts";

/**
 * Tells the caller `fact`, which makes room before the page takes a change in. From here to the next
 * result the page computes, and whoever reads this limits that.
 */
export function makeRoom(fact: object) {
  if (followMode) process.stdout.write(`${JSON.stringify(fact)}\n`);
  settleAgain();
  allowAnimationsAgain();
  noteStyleInputChange();
}

/**
 * Gives the page a batch of what the server sent. The page is settled again after this. Only the page
 * that stays open can ask the server for what a message announces: some servers drop an update for good
 * when they are asked for a document at the wrong time.
 */
export async function takeWords(): Promise<number> {
  const refused = hasEvents() && hasOnlyRefusals();
  makeRoom({ follow: "heard", ...(refused && { refused }) });
  return takeServerEvents(followMode);
}

/** Whether the server, not the page's own start, asked for the page again. */
let reloads = false;
export function serverReloads(): boolean {
  return reloads;
}

/** What the page had loaded before it heard its server for the first time while it opened. */
export let inputsBeforeWords: ServedInput[] | undefined;

export async function takeOpeningWords(progress: Progress) {
  if (connections.opened === 0) return;
  forgetReload();
  let waited = 0;
  for (let batches = 0; !nextDocument(); batches += 1) {
    const started = wallClockNow();
    if (!(await serverGreets(waited, batches))) return;
    waited += wallClockNow() - started;
    inputsBeforeWords ??= servedInputs();
    await takeWords();
    await settleDocument(progress);
  }
  reloads = true;
}
