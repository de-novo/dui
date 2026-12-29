// Observe the browserless realm's own session entries. An address lives
// only until the next observation. Neither it nor history.state is exported.
import { pageAddress } from "../document/address-reads.mts";
import { baseUrl } from "../host/options.mts";
import { window } from "../host/sandbox.mjs";
import { dom, rules } from "../worker-rules.mts";
import { bindEntryHandles, type EntryHandles } from "./navigation.mts";

const kinds = new Map([
  [dom.HISTORY_PUSH, "push"],
  [dom.HISTORY_REPLACE, "replace"],
  [dom.HISTORY_FRAGMENT, "fragment"],
  [dom.REPLAY_BACK, "back"],
  [dom.REPLAY_FORWARD, "forward"],
]);
type Position = { document: number; entry: number; index: number; length: number };
type Change = {
  kind: string;
  from: Position;
  to: Position;
  pathChanged: boolean;
  queryChanged: boolean;
  fragmentChanged: boolean;
};

let history: ReturnType<typeof recorder> | undefined;

export function installHistoryObservation() {
  history = recorder();
}

export function savedEntry(receiver: History, push: boolean) {
  if (history && receiver === window.history)
    history.observe(push ? dom.HISTORY_PUSH : dom.HISTORY_REPLACE);
}

export function historyBinding() {
  if (!history) throw new Error("missing replay history binding");
  return history;
}

function recorder() {
  const original = window.document;
  const entries = new WeakMap<object, number>();
  let count = 1;
  let active = false;
  let linked = false;
  let exposed = false;
  let failed = 0;
  let address = pageAddress();
  let changes: Change[] = [];
  const handles: EntryHandles = bindEntryHandles((href, alternate) => {
    if (!active || window.document !== original) return false;
    let target: URL | undefined;
    try {
      target = new URL(href, original.baseURI);
    } catch {
      // A malformed address has no origin to compare.
    }
    const current = new URL(original.URL);
    const blocked = rules.dui_link_default(
      !!target &&
        target.origin === current.origin &&
        target.origin !== "null" &&
        !target.username &&
        !target.password,
      !!target &&
        target.href.includes("#") &&
        target.pathname === current.pathname &&
        target.search === current.search,
      alternate,
    );
    failed ||= blocked;
    return !!blocked;
  });
  rules.dui_history_start(window.history.length);
  entries.set(handles.current(), count);
  let position: Position = { document: 1, entry: count, index: 0, length: window.history.length };

  function observe(signal: number) {
    if (window.document !== original) {
      failed ||= dom.REPLAY_DOCUMENT_UNAVAILABLE;
      return;
    }
    const current = handles.current();
    const entry = entries.get(current) ?? ++count;
    entries.set(current, entry);
    const next = pageAddress();
    const length = window.history.length;
    const pathChanged = next.pathname !== address.pathname;
    const queryChanged = next.search !== address.search;
    const fragmentChanged = next.hash !== address.hash;
    const code = rules.dui_history_observe(
      signal,
      entry,
      length,
      pathChanged,
      queryChanged,
      fragmentChanged,
    );
    if (!code) return;
    const kind = kinds.get(code);
    if (!kind) {
      linked = false;
      failed ||= code;
      return;
    }
    const from = position;
    address = next;
    position = { document: from.document, entry, index: rules.dui_history_position(), length };
    exposed = true;
    if (!active) linked = false;
    else changes.push({ kind, from, to: position, pathChanged, queryChanged, fragmentChanged });
  }

  // Attach before the application listener counter and the client's code.
  const moved = (event: Event) => {
    if (event.isTrusted) observe(dom.HISTORY_OBSERVE);
  };
  window.addEventListener("popstate", moved);
  window.addEventListener("hashchange", moved);

  return {
    observe,
    startRoute() {
      observe(dom.HISTORY_OBSERVE);
      linked = window.document === original && address.href === new URL(baseUrl).href;
    },
    linked() {
      observe(dom.HISTORY_OBSERVE);
      return linked && window.document === original && pageAddress().href === address.href;
    },
    begin() {
      observe(dom.HISTORY_OBSERVE);
      changes = [];
      rules.dui_history_begin();
      active = true;
    },
    dispatch(back: boolean) {
      handles.traverse(back);
    },
    read(links: boolean) {
      observe(dom.HISTORY_OBSERVE);
      exposed ||= links;
      return exposed ? position : undefined;
    },
    changes() {
      observe(dom.HISTORY_OBSERVE);
      return changes.length ? changes.slice() : undefined;
    },
    end(traversal: boolean) {
      observe(dom.HISTORY_OBSERVE);
      active = false;
      if (traversal && !changes.length) failed ||= dom.REPLAY_HISTORY_UNAVAILABLE;
      return failed;
    },
  };
}
