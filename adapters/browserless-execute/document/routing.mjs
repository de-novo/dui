// Evidence for how the document addresses its routes.
import { state } from '../host/artifacts.mjs';
import { moduleError, reportedErrors, uncaughtErrors } from '../host/errors.mjs';
import { addressReads, noteAddressReads } from './address-reads.mts';
import { baseUrl } from '../host/options.mjs';
import { window } from '../host/sandbox.mjs';
import { moduleCache } from '../scripts/module-graph.mjs';
import {
  documentContent, mappedDocument, mappedPath, mountedBody, originalContent, retainsHeadings,
  retainsMountedBody, shellHasInitialMarkup, shellInlineScriptData, shellModuleScripts, sitePrefix,
} from './shell-content.mjs';

let observedFragmentChange = false;
const routingEvidence = {
  hashchangeListeners: 0,
  popstateListeners: 0,
  hashHistoryCalls: 0,
  pathHistoryCalls: 0,
  initialHash: window.location?.hash ?? '',
  initialPathname: window.location?.pathname ?? '/',
};
export function installRoutingEvidence() {
  noteAddressReads();
  if (state.archivedRoute || mappedPath) {
    window.addEventListener('hashchange', () => { observedFragmentChange = true; });
  }
  if (window.EventTarget?.prototype?.addEventListener) {
    const originalAddEventListener = window.EventTarget.prototype.addEventListener;
    window.EventTarget.prototype.addEventListener = function addEventListener(type, listener, options) {
      if (this === window && listener != null) {
        const kind = String(type).toLowerCase();
        if (kind === 'hashchange') routingEvidence.hashchangeListeners += 1;
        else if (kind === 'popstate') routingEvidence.popstateListeners += 1;
      }
      return originalAddEventListener.call(this, type, listener, options);
    };
  }
  if (window.History?.prototype) {
    for (const method of ['pushState', 'replaceState']) {
      const original = window.History.prototype[method];
      if (typeof original !== 'function') continue;
      window.History.prototype[method] = function wrappedHistoryState(stateObj, title, url) {
        if (url !== undefined && url !== null && String(url) !== '') {
          const raw = String(url);
          let isHashRoute = raw.startsWith('#/');
          if (!isHashRoute) {
            try {
              const parsed = new URL(raw, window.location.href);
              isHashRoute = parsed.hash.startsWith('#/');
            } catch {
              // Invalid URLs are left to the underlying history call.
            }
          }
          if (isHashRoute) routingEvidence.hashHistoryCalls += 1;
          else routingEvidence.pathHistoryCalls += 1;
        }
        return original.apply(this, arguments);
      };
    }
  }
}

// A router that keeps its route behind the `#` may listen to `popstate` alone. The links it draws
// still name its routes: `#/place`, and none names another path of the site.
function linksNameHashRoutes() {
  const links = [...(window.document?.querySelectorAll?.('a[href]') ?? [])].flatMap((link) => {
    try {
      const url = new URL(link.getAttribute('href'), window.document.baseURI);
      return url.origin === window.location.origin ? [url] : [];
    } catch {
      return [];
    }
  });
  const here = (url) => url.pathname === window.location.pathname || url.pathname === new URL(window.document.baseURI).pathname;
  return links.some((url) => url.hash.startsWith('#/')) && links.every(here);
}

// Evaluate DOM identity while the selected nodes are still connected.
// A later callback may replace them with identical markup, change URL
// history, or register a router after the selected time.
export function documentRouting(outputLocation) {
  const undisturbed = !moduleError && !uncaughtErrors.length && !reportedErrors.length;
  const settledHash = outputLocation.hash ?? '';
  const hashRouteChanged = settledHash.startsWith('#/') && settledHash !== routingEvidence.initialHash;
  const onhashchangeAssigned = typeof window.onhashchange === 'function';
  const onpopstateAssigned = typeof window.onpopstate === 'function';
  const hashEvidenceCount =
    routingEvidence.hashchangeListeners
    + (onhashchangeAssigned ? 1 : 0)
    + routingEvidence.hashHistoryCalls
    + (hashRouteChanged ? 1 : 0);
  const pathEvidenceCount =
    routingEvidence.popstateListeners
    + (onpopstateAssigned ? 1 : 0)
    + routingEvidence.pathHistoryCalls;
  const hashLinks = hashEvidenceCount === 0 && routingEvidence.popstateListeners > 0 &&
    routingEvidence.pathHistoryCalls === 0 && linksNameHashRoutes();
  // Editors can subscribe to fragment changes for document state. A listener
  // alone cannot displace a route-specific document with matching URL history.
  const currentContent = originalContent ? documentContent() : null;
  const retainedHeading = retainsHeadings(originalContent, currentContent);
  const retainedMappedContent = currentContent && originalContent.main === currentContent.main &&
    retainedHeading && originalContent.text === currentContent.text &&
    originalContent.title === currentContent.title && shellHasInitialMarkup && shellInlineScriptData > 0 &&
    shellModuleScripts > 0 && moduleCache.size > 0 && undisturbed;
  const unchangedAddress = outputLocation.href === baseUrl && !routingEvidence.initialHash &&
    !settledHash && !observedFragmentChange && !routingEvidence.hashHistoryCalls;
  const retainedBody = Boolean(mountedBody && undisturbed && retainsMountedBody());
  const retainedMappedPath = unchangedAddress && (retainedMappedContent || retainedBody) && !routingEvidence.pathHistoryCalls;
  const retainedDocumentPath = unchangedAddress &&
    ((state.archivedRoute === routingEvidence.initialPathname && routingEvidence.pathHistoryCalls > 0) ||
     (retainedMappedPath && hashEvidenceCount > 0));
  // Opened behind the hash, a page that asks for nothing else of its address finds its route there.
  const read = addressReads();
  const routeInFragment = routingEvidence.initialHash.startsWith('#/') && read.hash && !read.pathname &&
    !routingEvidence.pathHistoryCalls;
  const observedRoutingMode = retainedDocumentPath ? 'path'
    : hashEvidenceCount > 0 || hashLinks || routeInFragment ? 'hash' : (pathEvidenceCount > 0 ? 'path' : 'unresolved');
  return {
    observedMode: observedRoutingMode,
    ...(retainedDocumentPath ? { retainedDocumentPath: true } : {}),
    ...(retainedMappedPath && sitePrefix ? { retainedMappedRoute: mappedDocument.route } : {}),
    ...(mappedDocument ? { documentBinding: {
      matched: mappedPath,
      ...(mountedBody ? { retainedBody } : {}),
      original: Boolean(originalContent),
      retainedMain: Boolean(currentContent && originalContent.main === currentContent.main),
      retainedHeading,
      retainedText: Boolean(currentContent && originalContent.text === currentContent.text),
      retainedTitle: Boolean(currentContent && originalContent.title === currentContent.title),
      observedFragmentChange,
    } } : {}),
    hashchangeListeners: routingEvidence.hashchangeListeners + (onhashchangeAssigned ? 1 : 0),
    popstateListeners: routingEvidence.popstateListeners + (onpopstateAssigned ? 1 : 0),
    hashHistoryCalls: routingEvidence.hashHistoryCalls,
    pathHistoryCalls: routingEvidence.pathHistoryCalls,
    addressReads: read,
    hashRouteChanged,
    ...(hashLinks ? { hashLinks } : {}),
  };
}
