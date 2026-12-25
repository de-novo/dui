// The document of this process and its global object. Creating it is the one import-time
// effect: every other module only defines what `worker.mjs` installs later, in order.
import { JSDOM, requestInterceptor } from 'jsdom';
import { remoteStylesheetDecision } from '../remote-rules.mjs';
import {
  bindWindowForResources, fetchLocal, remoteResourceEntry, resourceEntry, stylesheetFetchOwner,
  stylesheetResponseDecision,
} from '../network/served-resources.mjs';
import { parseStyleBlocksWhenRead } from '../style/style-blocks.mts';
import { installSvgFontSizes } from '../style/svg-font-size.mjs';
import { fixStyleFacts } from '../style/window-facts/style-facts.mts';
import { html, readArtifact, servedContentType, state } from './artifacts.mjs';
import { baseUrl, documentScriptsMode } from './options.mjs';
import { fixEventTimes } from './event-times.mjs';
import { fixHardware } from './hardware.mjs';
import { nameInterface } from './interface-name.mts';
import { fixRealms } from './realms.mjs';

installSvgFontSizes();
parseStyleBlocksWhenRead();
fixRealms();
fixEventTimes();
fixHardware();
fixStyleFacts();

// jsdom fetches linked stylesheets (and their imports) through this interceptor, but it
// does not check the response's MIME type. The stylesheet decision is made here, the way
// a browser makes it, so a refused sheet never enters jsdom's CSSOM and its owner fires
// `error` rather than `load`.
const localResourceInterceptor = requestInterceptor(async (request, { element } = {}) => {
  const file = fetchLocal(request.url, false, stylesheetFetchOwner(element) ? 'style' : undefined);
  if (file) {
    let bytes;
    try {
      bytes = readArtifact(file);
    } catch {
      return new Response(null, { status: 404 });
    }
    if (stylesheetFetchOwner(element)) {
      // jsdom passes the element wrapper; this runs during parsing, before `window` is bound.
      const decision = stylesheetResponseDecision(file, request.url, element.ownerDocument);
      if (decision.outcome !== 'accepted') throw new Error(decision.reason);
    }
    const type = servedContentType(file);
    return new Response(bytes, { status: 200, headers: type ? { 'content-type': type } : {} });
  }
  const declared = resourceEntry(request.url);
  if (declared && typeof declared === 'object' && typeof declared.body === 'string') {
    return new Response(declared.body, { status: 200 });
  }
  const remote = stylesheetFetchOwner(element) ? remoteResourceEntry(request.url) : undefined;
  if (remote) {
    const decision = remoteStylesheetDecision(remote, request.url);
    if (decision.outcome === 'accepted') {
      return new Response(remote.body, { status: 200, headers: { 'content-type': decision.contentType } });
    }
    if (decision.outcome === 'refused') throw new Error(decision.reason);
  }
  return new Response(null, { status: 404 });
});

export const dom = new JSDOM(html, {
  url: baseUrl,
  runScripts: 'outside-only',
  includeNodeLocations: Boolean(documentScriptsMode && state._duiDialog),
  pretendToBeVisual: true,
  resources: { interceptors: [localResourceInterceptor] },
});
export const { window } = dom;
bindWindowForResources(window);
export const context = dom.getInternalVMContext();

export const missingBrowserApis = [];
export function recordMissingBrowserApi(name) {
  if (!missingBrowserApis.includes(name)) missingBrowserApis.push(name);
}
export function reportAbsentWindowApi(name) {
  if (!window[name]) recordMissingBrowserApi(name);
}

/** Defines a global of the document's window, or of another one. */
export function define(name, value, target = window) {
  nameInterface(name, value);
  try {
    Object.defineProperty(target, name, { value, configurable: true, writable: true });
  } catch {
    try { target[name] = value; } catch { recordMissingBrowserApi(name); }
  }
}
