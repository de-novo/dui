// Requests that nothing answers. They stay in the record as pending, and the page goes on waiting.
import { putUnits, rules } from "../worker-rules.mts";
import { network, type NetworkFact } from "./ledger.mts";

function forget(entry: NetworkFact) {
  const index = network.pending.lastIndexOf(entry);
  if (index >= 0) network.pending.splice(index, 1);
}

const abortedLater = new Map<number, NetworkFact>();
const ids = new WeakMap<NetworkFact, number>();
let nextId = 1;

/**
 * The page aborts a request that nothing answers. True when the abort takes effect.
 *
 * Virtual time passes at once, so after the document has settled every time limit of the page is
 * reached, however long. Such an abort says nothing about the screen: the request stays in the
 * record. Only the latest one of each address does, because a document can be followed for hours.
 */
export function abortWaiting(entry: NetworkFact): boolean {
  const deferred = rules.dui_task_defer_abort();
  const id = ids.get(entry) ?? nextId++;
  ids.set(entry, id);
  putUnits([entry.type, entry.method, entry.url].join("\0"));
  const previous = rules.dui_resource_abort(id, Boolean(deferred));
  if (previous === id) {
    forget(entry);
    return true;
  }
  const earlier = abortedLater.get(previous);
  if (earlier) {
    forget(earlier);
    abortedLater.delete(previous);
  }
  abortedLater.set(id, entry);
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
