// Requests that nothing answers. They stay in the record as pending, and the page goes on waiting.
import { runningTimeDependentCallback } from "../time/timer-arguments.mts";
import { network, type NetworkFact } from "./ledger.mts";

function forget(entry: NetworkFact) {
  const index = network.pending.lastIndexOf(entry);
  if (index >= 0) network.pending.splice(index, 1);
}

const abortedLater = new Map<string, NetworkFact>();

/**
 * The page aborts a request that nothing answers. True when the abort takes effect.
 *
 * Virtual time passes at once, so after the document has settled every time limit of the page is
 * reached, however long. Such an abort says nothing about the screen: the request stays in the
 * record. Only the latest one of each address does, because a document can be followed for hours.
 */
export function abortWaiting(entry: NetworkFact): boolean {
  if (!runningTimeDependentCallback) {
    forget(entry);
    return true;
  }
  const key = `${entry.type} ${entry.method ?? ""} ${entry.url}`;
  const earlier = abortedLater.get(key);
  if (earlier && earlier !== entry) forget(earlier);
  abortedLater.set(key, entry);
  return false;
}

/** The promise of a `fetch` that nothing answers. */
export function waitForAnswer(entry: NetworkFact, signal: AbortSignal | null | undefined) {
  return new Promise<never>((_, reject) => {
    signal?.addEventListener(
      "abort",
      () => {
        if (abortWaiting(entry)) reject(signal.reason);
      },
      { once: true },
    );
  });
}
