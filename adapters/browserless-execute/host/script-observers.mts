// Observers of what scripts do with the document. Both documents use this file as it is.
import { hostObserver } from "./observers.mts";

type Page = Window & typeof globalThis;
type Unparsed = { handle: MutationObserver; callback: MutationCallback };
const unparsed: Unparsed[] = [];

/** Runs `change`, a step of the parser. No observer of `scriptObserver` hears of it. */
export function withoutParserRecords(change: () => void) {
  for (const { handle, callback } of unparsed) {
    const records = handle.takeRecords();
    if (records.length) callback(records, handle);
  }
  change();
  for (const { handle } of unparsed) handle.takeRecords();
}

/** Observes what scripts do with the document. The nodes that the parser inserts are no news. */
export function scriptObserver(page: Page, callback: MutationCallback): MutationObserver {
  const handle = hostObserver(page, callback);
  unparsed.push({ handle, callback });
  return handle;
}
