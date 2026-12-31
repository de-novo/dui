// The document of this process and its global object. Creating it is the one import-time
// effect: every other module only defines what `worker.mjs` installs later, in order.
import { installEmailInput } from './email-input.mts';
import { JSDOM, VirtualConsole, requestInterceptor } from 'jsdom';
import InputImpl from 'jsdom/lib/jsdom/living/nodes/HTMLInputElement-impl.js';
import { remoteStylesheetDecision } from '../remote-rules.mjs';
import { network } from '../network/ledger.mts';
import {
  bindWindowForResources, fetchLocal, remoteResourceEntry, resourceEntry, stylesheetFetchOwner,
  stylesheetResponseDecision,
} from '../network/served-resources.mts';
import { parseStyleBlocksWhenRead, trackStyleLocations } from '../style/style-blocks.mts';
import { installSvgFontSizes } from '../style/window-facts/computed-styles.mts';
import { fixStyleFacts } from '../style/window-facts/style-facts.mts';
import { html, readArtifact, servedContentType, state } from './artifacts.mjs';
import { requestFails } from './page-objects.mts';
import { baseUrl, documentScriptsMode } from './options.mts';
import { fixEventTimes } from '../time/instant-host.mts';
import { fixHardware } from './hardware.mts';
import { nameInterface } from './interface-name.mts';
import { fixRealms } from './realms.mts';
import { installRangeInput, bindRangeInput } from './range-input.mts';
import { bindFormDataAttributes, installFormData } from './form-data.mts';
import { installReflection } from './reflection.mts';

bindFormDataAttributes();
installEmailInput(InputImpl.implementation.prototype);
installRangeInput();
installSvgFontSizes();
parseStyleBlocksWhenRead();
fixRealms();
fixEventTimes();
fixHardware();
fixStyleFacts();

/**
 * Whether a frame would show a page that is already twice around it. A browser leaves such a
 * frame empty (HTML, "process the iframe attributes"); Chrome lets a page show itself once.
 */
function nestsWithoutEnd(element, url) {
  if (element?.localName !== 'iframe' && element?.localName !== 'frame') return false;
  const address = url.split('#', 1)[0];
  let around = 0;
  let view = element.ownerDocument.defaultView;
  while (view) {
    if (view.document.URL.split('#', 1)[0] === address) around += 1;
    if (view.parent === view) break;
    view = view.parent;
  }
  return around > 1;
}

// jsdom fetches linked stylesheets (and their imports) through this interceptor, but it
// does not check the response's MIME type. The stylesheet decision is made here, the way
// a browser makes it, so a refused sheet never enters jsdom's CSSOM and its owner fires
// `error` rather than `load`.
const localResourceInterceptor = requestInterceptor(async (request, { element } = {}) => {
  if (request.url.startsWith('blob:')) {
    const type = element?.localName ?? 'resource';
    network.pending.push({ url: 'blob:', type, source: 'unavailable', reason: 'blob URL unavailable for ' + type });
    return new Response(null, { status: 404 });
  }
  if (nestsWithoutEnd(element, request.url)) {
    return new Response('', { status: 200, headers: { 'content-type': 'text/html' } });
  }
  if (stylesheetFetchOwner(element) && requestFails('stylesheet', request.url)) throw new Error('declared-failure');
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

// What the engine itself cannot do goes to the error channel of the worker. What the page logs goes
// nowhere: the standard output is the channel to the host, and text of a page must not be read as
// a message of ours. The report lists the errors of the page.
const ENGINE_ERRORS = ['css-parsing', 'not-implemented', 'resource-loading', 'xml-parsing'];
const engineMessages = new VirtualConsole();
engineMessages.on('jsdomError', (error) => {
  if (ENGINE_ERRORS.includes(error.type)) console.error(error.message);
});

export const dom = new JSDOM(html, {
  url: baseUrl,
  virtualConsole: engineMessages,
  runScripts: 'outside-only',
  includeNodeLocations: Boolean(documentScriptsMode && state._duiDialog) || trackStyleLocations(html),
  pretendToBeVisual: true,
  resources: { interceptors: [localResourceInterceptor] },
});
export const { window } = dom;
// jsdom lets a repeated html or body tag replace attributes. The host has read the first values.
for (const [name, attributes] of state._duiJoinedAttributes ?? []) {
  const element = name === 'html' ? window.document.documentElement : window.document.body;
  for (const [attribute, value] of attributes) {
    const own = element?.getAttributeNode(attribute);
    if (own && own.value !== value) own.value = value;
  }
}
// The initial mounted document snapshot reads hidden during module loading.
// Use the same IDL values before and after the application's scripts run.
installFormData(window);
installReflection(window);
bindRangeInput(window);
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
