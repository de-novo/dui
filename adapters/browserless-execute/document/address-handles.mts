import { watchAnimation } from "../time/css-animation.mts";
// The listener and history hooks need live objects from this Window.
// Keep URL resolution and object identity at that boundary.
import { state } from "../host/artifacts.mjs";
import { installHistoryObservation, savedEntry } from "../run/replay-history.mts";
import { moduleError, reportedErrors, uncaughtErrors } from "../host/error-handles.mts";
import { baseUrl } from "../host/options.mts";
import { window } from "../host/sandbox.mjs";
import { moduleCache } from "../scripts/module-graph.mjs";
import { dom, rules } from "../worker-rules.mts";
import { addressReads, noteAddressReads, type pageAddress } from "./address-reads.mts";
import {
  headingsMatch,
  initialShell,
  mainContent,
  mappedDocument,
  mappedPath,
  mountedBody,
  original,
  retainedBody,
  shellInlineScriptData,
  shellModuleScripts,
  sitePrefix,
} from "./observations.mts";

const { location, document } = window;
const initialHash = location.hash;
const initialPathname = location.pathname;
let observedFragmentChange = false;
let hashListeners = 0;
let pathListeners = 0;
let hashHistoryCalls = 0;
let pathHistoryCalls = 0;

export function installRoutingEvidence() {
  noteAddressReads();
  if (state._duiReplay) installHistoryObservation();
  if (state.archivedRoute || mappedPath) {
    window.addEventListener("hashchange", () => {
      observedFragmentChange = true;
    });
  }

  const events = window.EventTarget.prototype;
  const originalAdd = events.addEventListener;
  events.addEventListener = function addEventListener(type, listener, _options) {
    if (this === window && listener != null) {
      const name = String(type).toLowerCase();
      if (name === "hashchange") hashListeners++;
      if (name === "popstate") pathListeners++;
    }
    const result = Reflect.apply(originalAdd, this, arguments);
    if (type === "animationend" && listener != null) watchAnimation(this);
    return result;
  };
  for (const method of ["pushState", "replaceState"] as const) {
    const prototype = window.History.prototype;
    const original = prototype[method];
    prototype[method] = function wrappedHistoryState(_data, _title, url) {
      if (url != null && String(url) !== "") {
        const raw = String(url);
        let hash = raw.startsWith("#/");
        if (!hash) {
          try {
            hash = new URL(raw, location.href).hash.startsWith("#/");
          } catch {
            // The original method reports an invalid URL to the application.
          }
        }
        if (hash) hashHistoryCalls++;
        else pathHistoryCalls++;
      }
      const result = Reflect.apply(original, this, arguments);
      savedEntry(this, method === "pushState");
      return result;
    };
  }
}

// Read the captured address. Accessing Location.pathname here would
// attribute the worker's own link comparison to the application.
function linkFacts(pathname: string) {
  let links = 0;
  for (const link of document.querySelectorAll("a[href]")) {
    try {
      const url = new URL(link.getAttribute("href") ?? "", document.baseURI);
      links = rules.dui_dom_link(
        links,
        url.origin === location.origin,
        url.hash.startsWith("#/"),
        url.pathname === pathname || url.pathname === new URL(document.baseURI).pathname,
      );
    } catch {
      // An unresolvable href has no origin, pathname or fragment to report.
    }
  }
  return links;
}

export function documentRouting(output: ReturnType<typeof pageAddress>) {
  const clean = !moduleError && !uncaughtErrors.length && !reportedErrors.length;
  const hashchangeListeners = hashListeners + Number(typeof window.onhashchange === "function");
  const onPop = typeof window.onpopstate === "function";
  const history = rules.dui_dom_history(
    hashchangeListeners,
    pathListeners,
    hashHistoryCalls,
    pathHistoryCalls,
    onPop,
    output.hash.startsWith("#/"),
    output.hash === initialHash,
  );
  const links = history & dom.SCAN_LINKS ? linkFacts(output.pathname) : 0;
  const current = original ? mainContent() : null;
  const retainedMain = Boolean(current && original?.main === current.main);
  const retainedHeading = headingsMatch(current);
  const retainedText = Boolean(current && original?.text === current.text);
  const retainedTitle = Boolean(current && original?.title === current.title);
  const sameContent = rules.dui_dom_retains_content(
    retainedMain,
    retainedHeading,
    retainedText,
    retainedTitle,
    Boolean(initialShell.size),
    shellInlineScriptData,
    shellModuleScripts,
    moduleCache.size,
  );
  const unchanged = rules.dui_dom_address(
    output.href === baseUrl,
    Boolean(initialHash),
    Boolean(output.hash),
    observedFragmentChange,
    hashHistoryCalls,
  );
  const body = clean && retainedBody();
  const read = addressReads();
  const flags = rules.dui_dom_route(
    history,
    links,
    initialHash.startsWith("#/"),
    read.hash,
    read.pathname,
    Boolean(unchanged),
    state.archivedRoute === initialPathname,
    pathHistoryCalls,
    clean,
    body,
    Boolean(sameContent),
  );
  return {
    observedMode: flags & dom.HASH ? "hash" : flags & dom.PATH ? "path" : "unresolved",
    ...(flags & dom.RETAINED_PATH ? { retainedDocumentPath: true } : {}),
    ...(flags & dom.RETAINED_ROUTE && sitePrefix
      ? { retainedMappedRoute: mappedDocument?.route }
      : {}),
    ...(mappedDocument
      ? {
          documentBinding: {
            matched: mappedPath,
            ...(mountedBody ? { retainedBody: Boolean(flags & dom.RETAINED_BODY) } : {}),
            original: Boolean(original),
            retainedMain,
            retainedHeading,
            retainedText,
            retainedTitle,
            observedFragmentChange,
          },
        }
      : {}),
    hashchangeListeners,
    popstateListeners: pathListeners + Number(onPop),
    hashHistoryCalls,
    pathHistoryCalls,
    addressReads: read,
    hashRouteChanged: Boolean(flags & dom.HASH_CHANGED),
    ...(flags & dom.HASH_LINKS ? { hashLinks: true } : {}),
  };
}
