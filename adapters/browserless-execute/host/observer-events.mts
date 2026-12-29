// jsdom 31.0.1 imports these functions by value from attributes,
// CharacterData, Node and shadow-dom. Load after the window facts, before
// jsdom constructs its document. Recheck this boundary on engine updates.
// @ts-expect-error jsdom has no declarations for its engine interfaces.
import engine from "jsdom/lib/jsdom/living/helpers/mutation-observers.js";
import metadata from "jsdom/package.json" with { type: "json" };

export type NodeHandle = { readonly parentNode: NodeHandle | null; readonly _globalObject: Window };
type Sibling = NodeHandle | null;
type Feed = {
  observing(): boolean;
  record(input: {
    type: MutationRecordType;
    target: NodeHandle;
    attributeName: string | null;
    attributeNamespace: string | null;
    oldValue: string | null;
    addedNodes: readonly NodeHandle[];
    removedNodes: readonly NodeHandle[];
    previousSibling: Sibling;
    nextSibling: Sibling;
  }): void;
  signal(slot: NodeHandle): void;
};

const native = { ...engine };
if (metadata.version !== "31.0.1" || !Array.isArray(native.signalSlotList)) {
  throw new Error("Unsupported mutation observer engine binding.");
}

let feed: Feed | undefined;
let sawTree = false;
const signals: NodeHandle[] = [];

// Page observers never enter the native monitor list. Forward each input
// unchanged for host evidence and supply the live nodes to the Rust agent.
function record(
  type: MutationRecordType,
  target: NodeHandle,
  attributeName: string | null,
  attributeNamespace: string | null,
  oldValue: string | null,
  addedNodes: NodeHandle[] = [],
  removedNodes: NodeHandle[] = [],
  previousSibling: Sibling = null,
  nextSibling: Sibling = null,
) {
  feed!.record({
    type,
    target,
    attributeName,
    attributeNamespace,
    oldValue,
    addedNodes,
    removedNodes,
    previousSibling,
    nextSibling,
  });
}

// The only external request for a job in this engine is signal-a-slot-change.
// Give the producer a separate input buffer. The engine's monitor job can
// neither consume that buffer nor fire a duplicate slotchange.
function signal() {
  if (!feed) return;
  for (const slot of signals) feed.signal(slot);
  signals.length = 0;
}

Object.assign(engine, {
  queueMutationRecord(...args: Parameters<typeof record>) {
    native.queueMutationRecord(...args);
    if (feed?.observing()) record(...args);
  },
  queueAttributeMutationRecord(
    target: NodeHandle,
    name: string,
    namespace: string | null,
    old: string | null,
  ) {
    native.queueAttributeMutationRecord(target, name, namespace, old);
    if (feed?.observing()) record("attributes", target, name, namespace, old);
  },
  queueTreeMutationRecord(
    target: NodeHandle,
    added: NodeHandle[],
    removed: NodeHandle[],
    before: Sibling,
    after: Sibling,
  ) {
    sawTree = true;
    native.queueTreeMutationRecord(target, added, removed, before, after);
    if (feed?.observing())
      record("childList", target, null, null, null, added, removed, before, after);
  },
  signalSlotList: signals,
  queueMutationObserverMicrotask: signal,
});

export function bindObserverEvents(listener: Feed) {
  // Parsing always inserts the document element. A missing event means
  // the engine captured another binding before this module loaded.
  if (!sawTree || feed) throw new Error("Unexpected mutation observer initialization order.");
  feed = listener;
  signal();
}
