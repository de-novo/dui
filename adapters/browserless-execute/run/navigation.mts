// A document that asks for another one. This runtime holds one document: what the page wants
// next is noted here, and whoever started the runtime opens it afresh.
// @ts-expect-error jsdom ships no types for the objects behind its wrappers.
import idlUtils from "jsdom/lib/generated/idl/utils.js";
import { setTimeout as nextTask } from "node:timers/promises";
import { window } from "../host/sandbox.mjs";
import { hostWork } from "../time/instant-host.mts";
import { page, putUnits, rules } from "../worker-rules.mts";

/** `url` is absent when the page asked for itself again. */
export type NextDocument = { url?: string };

let next: NextDocument | null = null;

const withoutFragment = (url: string) => url.split("#", 1)[0];

/** Follows `location.reload()`, and `assign`, `replace` and the setters of `location` to another document. */
export function installNavigation() {
  const { location, document } = window;
  const inside = Object.getPrototypeOf(idlUtils.implForWrapper(location));
  // The first request stands: an address named before a reload is where the page was going.
  inside.reload = () => {
    next ??= {};
  };
  const navigate = inside._locationObjectNavigate;
  inside._locationObjectNavigate = function (record: object, options?: object) {
    const url = String(new window.URL(serialized(record)));
    const current = document.URL;
    // One more unit than the document's address tells the two apart. The rest can be a whole file.
    putUnits(current + url.slice(0, current.length + 1));
    const goes = rules.dui_navigation(current.length);
    if (goes === page.opening.STAY) return navigate.call(this, record, options);
    next = goes === page.opening.AGAIN ? {} : { url };
  };
}

// The address record of the DOM engine, written out by the engine itself.
function serialized(record: object): string {
  const holder = Object.create(idlUtils.implForWrapper(window.location), {
    _url: { value: record },
  });
  return holder.href;
}

export function nextDocument(): NextDocument | null {
  return next;
}

/** A reload while the page opens leads to the same page again; only another address is followed. */
export function forgetReload() {
  if (next && !next.url) next = null;
}

export type EntryHandles = { current(): object; traverse(back: boolean): void };

// jsdom posts navigation and event delivery as separate host tasks. Join
// these turns to the existing checkpoint. They never advance virtual time.
function navigationTasks() {
  void hostWork(nextTask(0).then(() => nextTask(0)));
}

export function bindEntryHandles(
  block: (href: string, alternate: boolean) => boolean,
): EntryHandles {
  const { history, document, location } = window;
  const session = idlUtils.implForWrapper(history)._window._sessionHistory;
  const traverse = session.traverseByDelta;
  session.traverseByDelta = function (delta: number) {
    const result = traverse.call(this, delta);
    navigationTasks();
    return result;
  };
  // The DOM engine invokes activation only after an uncancelled click.
  // A router that prevented default has already handled its own link.
  const links = Object.getPrototypeOf(idlUtils.implForWrapper(document.createElement("a")));
  const activate = links._activationBehavior;
  links._activationBehavior = function () {
    const link = idlUtils.wrapperForImpl(this) as HTMLAnchorElement;
    const name =
      link.getAttribute("target") ??
      link.ownerDocument.querySelector("base[target]")?.getAttribute("target");
    if (
      link.hasAttribute("href") &&
      block(
        link.href,
        link.hasAttribute("download") ||
          link.ownerDocument !== document ||
          (!!name && name.toLowerCase() !== "_self"),
      )
    )
      return;
    const result = Reflect.apply(activate, this, arguments);
    navigationTasks();
    return result;
  };
  // Keep follow-mode's prototype hooks in the chain for the opening page.
  const inside = idlUtils.implForWrapper(location);
  const prototype = Object.getPrototypeOf(inside);
  inside._locationObjectNavigate = function (record: object, options?: object) {
    if (block(serialized(record), false)) return;
    const result = prototype._locationObjectNavigate.call(this, record, options);
    navigationTasks();
    return result;
  };
  inside.reload = function () {
    if (!block(withoutFragment(document.URL), false)) return prototype.reload.call(this);
  };
  const { back, forward } = history;
  return {
    current: () => session.currentEntry,
    traverse: (reverse) => (reverse ? back : forward).call(history),
  };
}
