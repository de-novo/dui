// A document that asks for another one. This runtime holds one document: what the page wants
// next is noted here, and whoever started the runtime opens it afresh.
// @ts-expect-error jsdom ships no types for the objects behind its wrappers.
import idlUtils from "jsdom/lib/generated/idl/utils.js";
import { window } from "../host/sandbox.mjs";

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
    const sameDocument =
      url.includes("#") && withoutFragment(url) === withoutFragment(document.URL);
    if (sameDocument || !/^https?:/.test(url)) return navigate.call(this, record, options);
    next = url === document.URL ? {} : { url };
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
