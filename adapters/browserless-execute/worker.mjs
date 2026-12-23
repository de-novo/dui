#!/usr/bin/env node
// Sandboxed browserless execution worker. Generic: project-specific bootstrap data is an explicit input.
import { checkIntegrity, classicScriptUrl, executableClassicScript, recordedScripts } from './document-scripts.mjs';
import { JSDOM, requestInterceptor } from 'jsdom';
import parseDataUrl from 'data-urls';
import { corsDecision, imageResponseDecision, mimeEssence, remoteBodyBytes, remoteStylesheetDecision } from './remote-rules.mjs';
import { parseUrangeList } from './font-urange.mjs';
import { keyframesOf, keyframesRule, timingOf } from './script-effects.mjs';
import vm from 'node:vm';
import { brotliDecompressSync, deflateSync, inflateSync } from 'node:zlib';
import { createHash } from 'node:crypto';
import { CanvasFrame, observeCanvasCalls, observePaths } from './canvas-frame.mjs';
import {
  createDeterministicCrypto,
  createSeededPrng,
  defaultLocale,
  defaultNow,
  defaultSeed,
  defaultTimezone,
  determinismSchemaVersion,
  fixedDate,
} from './determinism.mjs';
import { createMemoryCheckpoint } from './memory-checkpoint.mjs';
import { installPopoverSupport } from './popover.mjs';
import { promiseHooks, setFlagsFromString } from 'node:v8';
import { readSync, writeSync, readFileSync, writeFileSync, mkdirSync, existsSync, realpathSync, readdirSync, statSync, lstatSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL, fileURLToPath } from 'node:url';
// jsdom keeps the parser's document mode (no-quirks, limited-quirks or quirks) on the
// document implementation; its public `compatMode` collapses it to doctype presence.
import idlUtils from 'jsdom/lib/generated/idl/utils.js';
import cssResolver from 'jsdom/lib/jsdom/living/css/resolve.js';
import customElementReactions from 'jsdom/lib/jsdom/living/helpers/custom-elements.js';
import cssParseContext from 'jsdom/lib/jsdom/living/css/parse/context.js';
import cssParser from 'jsdom/lib/jsdom/living/css/parse/parser.js';
import cssSerialize from 'jsdom/lib/jsdom/living/css/serialize.js';
import cssValues from 'jsdom/lib/jsdom/living/css/values/value.js';
import { getDocumentStyleState } from 'jsdom/lib/jsdom/living/css/utils/style.js';
// The executor's resource loader assigns content types from data, never from code branches.
import servedContentTypeTable from '../../rules/served-content-types.v1.json' with { type: 'json' };
// Reference-browser global interface facts used for runtime feature-detection evidence.
import browserWindowApiCatalog from '../../rules/browser-window-apis.v1.json' with { type: 'json' };
// Standard WebIDL interface attribute facts used to record assignments to
// accessors the runtime does not implement, so the gap is evidence.
import webidlAccessorCatalog from '../../rules/webidl-accessors.v1.json' with { type: 'json' };

// SVG presentation attributes participate before author rules. The DOM
// engine currently omits them. Consult its matched declarations *after*
// normal resolution so selectors, shorthands and live CSSOM changes keep
// their normal priority. The hook is confined to this worker process.
const { ceReactionsPreSteps, ceReactionsPostSteps } = customElementReactions;
const resolvedProperty = cssResolver.getResolvedPropertyValue;
function installSvgFontSizes() {
  cssResolver.getResolvedPropertyValue = function (property, element) {
    const resolved = resolvedProperty(property, element);
    if (property !== 'font-size' || !resolved || element?.namespaceURI !== 'http://www.w3.org/2000/svg') {
      return resolved;
    }
    const states = getDocumentStyleState(element._ownerDocument).elements;
    const pixels = value => Number.isFinite(value) ? `${value}px` : resolved;
    const scaledPixels = (base, factor) => base?.endsWith('px')
      ? pixels(Number(base.slice(0, -2)) * factor) : resolved;
    let scale = 1;
    for (let node = element; node?.namespaceURI === 'http://www.w3.org/2000/svg';
      node = cssResolver.getInheritanceParent(node)) {
      const declarations = states?.get(node)?.declared?.get('font-size');
      if (!declarations) return resolved;
      if (declarations.length) break;
      const attribute = node.getAttributeNS(null, 'font-size');
      if (attribute === null) continue;
      // SVG user units and CSS pixels have the same computed magnitude.
      // Relative attributes accumulate only through otherwise inherited sizes.
      const match = /^([+]?(?:[0-9]+(?:\.[0-9]+)?|\.[0-9]+))(px|em|rem|%)?$/i.exec(attribute.trim());
      if (!match) return resolved;
      const value = Number(match[1]);
      const unit = match[2]?.toLowerCase();
      if (!unit || unit === 'px') return pixels(value * scale);
      if (unit === 'rem') {
        const root = element._ownerDocument.documentElement;
        if (root?.namespaceURI !== 'http://www.w3.org/1999/xhtml') return resolved;
        return scaledPixels(resolvedProperty('font-size', root), value * scale);
      }
      scale *= unit === '%' ? value / 100 : value;
    }
    // At a declaration or the SVG boundary, the engine has already
    // computed the inherited base. Never parse a partial or non-pixel value.
    return scale === 1 ? resolved : scaledPixels(resolved, scale);
  };
}
installSvgFontSizes();

function opt(name) {
  const i = process.argv.indexOf(name);
  return i >= 0 ? process.argv[i + 1] : undefined;
}
function num(name, fallback) {
  const n = Number(opt(name));
  return Number.isFinite(n) && n > 0 ? n : fallback;
}
const htmlPath = opt('--html');
const root = path.resolve(opt('--root') ?? (htmlPath ? path.dirname(htmlPath) : process.cwd()));
const out = path.resolve(opt('--out') ?? 'browserless-dom.json');
const baseUrl = opt('--base-url') ?? 'https://dui.local/';
const width = num('--width', 1440);
const height = num('--height', 920);
const fixedNow = Number(opt('--fixed-now') ?? defaultNow);
const seed = Number(opt('--seed') ?? defaultSeed);
const statePath = opt('--state-json');
const entryOverride = opt('--module');
const bootstrapPath = opt('--bootstrap-js');
const measurementsPath = opt('--measurements');
const probeGlobalName = opt('--probe-global');
const heapCapBytes = num('--heap-cap-bytes', 0);
const documentScriptsMode = process.argv.includes('--document-scripts');
const shellClassicScriptsMode = process.argv.includes('--shell-classic-scripts');
const projectRoot = opt('--project-root') ? path.resolve(opt('--project-root')) : null;
if (!htmlPath) {
  console.error('usage: execute-browserless.mjs --html index.html --root DIR [--module assets/x.js] [--state-json state.json] [--bootstrap-js bootstrap.js] --out dom.json');
  process.exit(2);
}
const started = performance.now();
// Hash the actual bytes passed to the runtime, including lazy imports. A
// post-run stat cannot identify the bytes consumed during a concurrent build.
// Paths travel only to the host, which checks containment and strips this
// private field before returning application evidence.
const artifactReads = new Map();
let artifactConflict = false;
function readArtifact(file, encoding, kind = 'asset') {
  const bytes = readFileSync(file);
  // Local resource resolution can return a canonical path even when the
  // CLI's temporary directory has a platform alias (for example /var).
  let relative = '';
  if (kind === 'asset') {
    const base = file.startsWith(rootReal + path.sep) ? rootReal : root;
    relative = path.relative(base, file).split(path.sep).join('/');
  }
  const key = kind + ':' + relative;
  const digest = createHash('sha256').update(bytes).digest('hex');
  const prior = artifactReads.get(key);
  if ((prior && prior.sha256 !== digest) || (!prior && artifactReads.size >= 8192) ||
      Buffer.byteLength(relative) > 4096) {
    artifactConflict = true;
  } else if (!prior) {
    artifactReads.set(key, { kind, relative, sha256: digest });
  }
  return encoding ? bytes.toString(encoding) : bytes;
}
const html = readArtifact(htmlPath, 'utf8', 'html');
const state = statePath ? JSON.parse(readFileSync(statePath, 'utf8')) : {};
// Remote stylesheets the shell read before execution (#935), keyed by absolute URL. This
// process never uses the network: a remote URL is answered only from this input.
const remoteResources = state.environment?.remoteResources ?? {};
const rootReal = realpathSync(root);
const assetPrefix = state._duiAssetPrefix;
if (assetPrefix !== undefined && (typeof assetPrefix !== 'string' || assetPrefix.length > 1024 ||
    !/^\/(?:[a-zA-Z0-9._~-]+\/)+$/.test(assetPrefix) ||
    assetPrefix.split('/').some(part => part === '.' || part === '..'))) {
  throw new Error('invalid artifact asset prefix');
}

// The public asset directory is independent of the selected page URL. A missing
// binding must never retry against dist, a suffix match, or a different origin.
function mountedAsset(url, moduleRole) {
  if (url.origin !== new URL(baseUrl).origin || !['http:', 'https:'].includes(url.protocol) ||
      url.username || url.password || !url.pathname.startsWith(assetPrefix)) return null;
  const relative = url.pathname.slice(assetPrefix.length);
  if (relative.includes('%') || relative.split('/').some(part => !part || part === '.' || part === '..')) return null;
  const file = path.join(rootReal, relative);
  try {
    if (!insideRoot(file) || realpathSync(file) !== file || !statSync(file).isFile()) return null;
    return file;
  } catch (error) {
    if (moduleRole && error.code === 'ENOENT') throw moduleFileError(file, moduleRole);
    return null;
  }
}

function insideRoot(file, base = rootReal) {
  let real;
  try {
    real = realpathSync(file);
  } catch {
    real = path.normalize(file);
  }
  return real === base || real.startsWith(base + path.sep);
}

// jsdom can ask for a subresource while the JSDOM constructor is still returning, before
// this module's `window` binding is initialized. Resource resolution therefore uses this
// earlier var binding, assigned right after construction, and falls back to the input base URL.
var windowForResources;
function bindWindowForResources(created) {
  windowForResources = created;
}
// jsdom fetches linked stylesheets (and their imports) through this interceptor, but it
// does not check the response's MIME type. The stylesheet decision is made here, the way
// a browser makes it, so a refused sheet never enters jsdom's CSSOM and its owner fires
// `error` rather than `load`.
const localResourceInterceptor = requestInterceptor(async (request, { element } = {}) => {
  const file = resolveLocal(request.url);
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

// V8 exposes its GC hook only to contexts created while the flag is on. Capture the hook
// in a host-only context, then turn the flag back off before the document context exists.
setFlagsFromString('--expose-gc');
const gcHookContext = vm.createContext({});
const collectGarbageNow = vm.runInContext('gc', gcHookContext);
setFlagsFromString('--no-expose-gc');

const dom = new JSDOM(html, {
  url: baseUrl,
  runScripts: 'outside-only',
  includeNodeLocations: Boolean(documentScriptsMode && state._duiDialog),
  pretendToBeVisual: true,
  resources: { interceptors: [localResourceInterceptor] },
});
const { window } = dom;
bindWindowForResources(window);
const context = dom.getInternalVMContext();
const errors = [];

const memoryCheckpoints = [];
function memoryEvidence() {
  if (!heapCapBytes) return undefined;
  const peak = memoryCheckpoints.reduce(
    (largest, entry) => (entry.measuredBytes > largest.measuredBytes ? entry : largest),
    { measuredBytes: 0, checkpoint: 'none' },
  );
  return {
    measured: 'v8-heap-used-plus-external-after-forced-gc',
    capBytes: heapCapBytes,
    peak,
    checkpoints: memoryCheckpoints,
  };
}
function writeMemoryCapFailure(entry) {
  mkdirSync(path.dirname(out), { recursive: true });
  const report = {
    completedWithoutFatalError: false,
    failure: {
      code: 'memory-cap-exceeded',
      error: {
        name: 'MemoryCapExceeded',
        message: `heap+external ${entry.measuredBytes} bytes exceeds ${entry.capBytes} bytes at checkpoint ${entry.checkpoint}`,
        measuredBytes: entry.measuredBytes,
        capBytes: entry.capBytes,
        checkpoint: entry.checkpoint,
      },
    },
    memory: memoryEvidence(),
    metrics: {
      wallMs: Math.round((performance.now() - started) * 100) / 100,
      rssBytes: process.memoryUsage().rss,
      maxRssBytes: process.resourceUsage().maxRSS * 1024,
    },
  };
  writeFileSync(out, `${JSON.stringify(report)}\n`);
  process.exit(0);
}
const memoryCheckpoint = createMemoryCheckpoint(
  heapCapBytes, collectGarbageNow, hostTaskBoundary,
  memoryCheckpoints, writeMemoryCapFailure,
);

// Errors the module loader raises itself because a requested module file cannot be
// loaded (missing, or outside the artifact root). They carry a structured phase so the
// host never classifies failures by message text.
const moduleLoadErrors = new WeakMap();
function moduleLoadError(message, missing = null) {
  const error = new Error(message);
  moduleLoadErrors.set(error, missing);
  return error;
}
// A nonexistent leaf cannot be canonicalized. The selected root itself
// may have an alias (e.g. macOS temporary directories). Check from its real
// directory, without following links or changing what the loader can read.
function missingArtifactFile(file) {
  const base = [root, rootReal].find(dir => file.startsWith(dir + path.sep));
  if (!base) return false;
  let current = rootReal;
  try {
    for (const part of path.relative(base, file).split(path.sep)) {
      current = path.join(current, part);
      const info = lstatSync(current, { throwIfNoEntry: false });
      if (!info) return true;
      if (!info.isDirectory()) return false;
    }
  } catch { /* Unreadable paths do not establish absence. */ }
  return false;
}
function moduleFileError(file, role) {
  if (!missingArtifactFile(file)) return moduleLoadError('module unavailable under the artifact root');
  const message = role === 'entry'
    ? 'Client entry file missing. Select the matching compiled output directory.'
    : 'Imported module missing. Check that the compiled output includes all dependencies.';
  return moduleLoadError(message, { role, message });
}

// Event handler content attributes are input JavaScript, so the confined worker compiles
// and runs them instead of treating their effects as unknown. jsdom parses the attributes
// but, under `runScripts: "outside-only"`, never turns them into IDL event handlers. The
// compilation below follows the HTML handler shape: one `event` argument, the element as
// `this`, and the document/element scope chain. Compilation and execution stay inside the
// same vm context as every other document script.
const eventHandlerAttributes = new WeakMap();
function eventHandlerRecord(element) {
  let record = eventHandlerAttributes.get(element);
  if (!record) {
    record = new Map();
    eventHandlerAttributes.set(element, record);
  }
  return record;
}
function compileEventHandlerAttribute(element, attributeName) {
  if (!element || element.nodeType !== 1) return;
  const name = String(attributeName).toLowerCase();
  if (!name.startsWith('on') || name.length <= 2) return;
  const source = element.getAttribute(name);
  if (source === null) return;
  const record = eventHandlerRecord(element);
  const prior = record.get(name);
  if (prior?.source === source) return;
  const filename = `${path.resolve(htmlPath)}#${name}`;
  try {
    // HTML's event-handler scope chain includes the document and the target element.
    // `with` is required for that platform semantic; this is input execution, not a model.
    const handler = vm.runInContext(
      `(function(event){with(document){with(this){\n${source}\n}}})`,
      context,
      { filename },
    );
    element[name] = handler;
    record.set(name, { source, status: 'compiled' });
  } catch (error) {
    element[name] = null;
    record.set(name, { source, status: 'compile-error' });
    errors.push(serializeError(error, { type: 'event-handler-compile-error', attribute: name }));
  }
}
function compileEventHandlerAttributes(element) {
  if (!element?.attributes) return;
  for (const attribute of element.attributes) compileEventHandlerAttribute(element, attribute.name);
}
function compileEventHandlerTree(rootNode) {
  if (!rootNode || rootNode.nodeType !== 1) return;
  compileEventHandlerAttributes(rootNode);
  if (rootNode.querySelectorAll) {
    for (const element of rootNode.querySelectorAll('*')) compileEventHandlerAttributes(element);
  }
}
function installEventHandlerAttributes() {
  for (const element of window.document.querySelectorAll('*')) compileEventHandlerAttributes(element);
  if (window.Element?.prototype) {
    const originalSetAttribute = window.Element.prototype.setAttribute;
    window.Element.prototype.setAttribute = function setAttribute(name, value) {
      const result = originalSetAttribute.call(this, name, value);
      compileEventHandlerAttribute(this, name);
      return result;
    };
    const originalRemoveAttribute = window.Element.prototype.removeAttribute;
    window.Element.prototype.removeAttribute = function removeAttribute(name) {
      const result = originalRemoveAttribute.call(this, name);
      const key = String(name).toLowerCase();
      if (key.startsWith('on')) {
        eventHandlerRecord(this).delete(key);
        try { this[key] = null; } catch { /* readonly platform objects keep their own behaviour */ }
      }
      return result;
    };
  }
  if (window.EventTarget?.prototype?.dispatchEvent) {
    const originalDispatchEvent = window.EventTarget.prototype.dispatchEvent;
    window.EventTarget.prototype.dispatchEvent = function dispatchEvent(event) {
      if (this?.nodeType === 1 && event?.type) compileEventHandlerAttribute(this, `on${event.type}`);
      return originalDispatchEvent.call(this, event);
    };
  }
  const eventHandlerObserver = new window.MutationObserver((records) => {
    for (const record of records) {
      for (const node of record.addedNodes) compileEventHandlerTree(node);
    }
  });
  eventHandlerObserver.observe(window.document, { childList: true, subtree: true });
}
installEventHandlerAttributes();

const missingBrowserApis = [];
function recordMissingBrowserApi(name) {
  if (!missingBrowserApis.includes(name)) missingBrowserApis.push(name);
}
function reportAbsentWindowApi(name) {
  if (!window[name]) recordMissingBrowserApi(name);
}
const uncaughtErrors = [];
let moduleError = null;
function setModuleError(error) {
  moduleError = error;
}
const network = { answered: [], pending: [], failed: [] };
const clipboard = { writes: [], reads: [] };
const runtimeStorageReads = [];
const runtimeStorageReadIndexes = new Map();
function recordRuntimeStorageRead(area, key, value) {
  const valueType = value === null ? 'null' : typeof value;
  const recordKey = `${area}\u0000${key ?? ''}\u0000${valueType}\u0000${value != null}`;
  const existing = runtimeStorageReadIndexes.get(recordKey);
  if (existing !== undefined) {
    runtimeStorageReads[existing].count += 1;
    return;
  }
  if (runtimeStorageReads.length >= 512) return;
  runtimeStorageReadIndexes.set(recordKey, runtimeStorageReads.length);
  runtimeStorageReads.push({
    area,
    key: key == null ? null : String(key),
    valueType,
    present: value != null,
    count: 1,
    keyUnproven: key == null ? 'the runtime API exposes the whole cookie jar, so the consumed key is not observable' : undefined,
  });
}
// A literal mapped route is evidence only for the exact bytes selected by the CLI.
const mappedDocument = state._duiMappedDocument;
const sitePrefix = mappedDocument?.route ? assetPrefix : undefined;
const mappedPath = mappedDocument?.path === window.location.pathname &&
  mappedDocument.sha256 === createHash('sha256').update(html).digest('hex');
let observedFragmentChange = false;
const routingEvidence = {
  hashchangeListeners: 0,
  popstateListeners: 0,
  hashHistoryCalls: 0,
  pathHistoryCalls: 0,
  initialHash: window.location?.hash ?? '',
  initialPathname: window.location?.pathname ?? '/',
};
function installRoutingEvidence() {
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
installRoutingEvidence();
function serializeError(error, extra = {}) {
  // Only the loader can bind this evidence. Application errors and rethrows
  // can supply arbitrary messages, stacks and properties.
  const missing = moduleLoadErrors.get(error);
  if (missing) {
    return { ...extra, phase: 'module-load', missingModule: missing.role, name: 'Error', message: missing.message };
  }
  const isObject = error !== null && typeof error === 'object';
  const name = isObject && typeof error.name === 'string' && error.name ? error.name : undefined;
  const message = isObject && typeof error.message === 'string' ? error.message : String(error);
  const stack = isObject && typeof error.stack === 'string' && error.stack ? error.stack : undefined;
  return {
    ...extra,
    ...(isObject && moduleLoadErrors.has(error) ? { phase: 'module-load' } : {}),
    ...(name ? { name } : {}),
    message,
    ...(stack ? { stack } : {}),
  };
}
function recordUncaughtError(type, error) {
  const serialized = serializeError(error, { type });
  errors.push(serialized);
  uncaughtErrors.push(serialized);
}
function installHostErrorHandlers() {
  process.on('uncaughtException', (error) => {
    recordUncaughtError('uncaughtException', error);
  });
  process.on('unhandledRejection', (reason) => {
    recordUncaughtError('unhandledRejection', reason);
  });
}
installHostErrorHandlers();
const initialStylesheetOwners = new WeakMap(
  [...window.document.querySelectorAll('style, link')].filter(stylesheetOwner)
    .map((node) => [node, Boolean(node.sheet?.disabled ?? node.disabled)]),
);

function stylesheetOwner(node) {
  if (!node || node.nodeType !== 1) return false;
  if (node.closest?.('noscript')) return false;
  if (node.localName === 'style') return true;
  if (node.localName !== 'link') return false;
  return (node.getAttribute('rel') ?? '').split(/\s+/).some((part) => part.toLowerCase() === 'stylesheet');
}

// A style element's sheet is re-parsed from its text whenever the text changes, so the
// text is exactly its rules unless the sheet was changed afterwards through CSSOM. Those
// CSSOM writes are recorded here; such a sheet's serialization is its only record.
const cssomModifiedSheets = new WeakSet();
let scrollStyleRevision = 0;
let controlStateRevision = 0;
function noteControlStateChange() {
  noteStyleInputChange();
  controlStateRevision++;
}
function markCssomModified(sheet) {
  // A CSSOM write can start or change an animation without a mutation record,
  // so it advances the same clock document mutations do.
  noteStyleInputChange();
  if (sheet && typeof sheet === 'object') {
    cssomModifiedSheets.add(sheet);
    scrollStyleRevision++;
  }
}
function sheetOfRule(rule) {
  let current = rule;
  while (current && !current.parentStyleSheet && current.parentRule) current = current.parentRule;
  return current?.parentStyleSheet ?? null;
}
// Correlate custom-property writes with read order, never infer JS data flow.
// Do not stringify application objects or retain style objects in the report.
const dimensionWrites = [];
const writesByStyle = new WeakMap();
let dimensionWritesTruncated = 0;
function recordDimensionWrite(style, property, value) {
  if (typeof property !== 'string' || !property.startsWith('--') || property.length > 128
      || typeof value !== 'string' || value.length > 2048 || /["'\\/]/.test(value)
      || !/(?:^|[\s,(])[-+]?(?:NaN|Infinity)(?:px|rem|em|vh|vw|%)(?=$|[\s,)])/i.test(value)) return;
  if (dimensionWrites.length >= 32) {
    dimensionWritesTruncated++;
    return;
  }
  const row = { property, afterRead: measurementReadCount, precedingNonFiniteRead: lastNonFiniteRead };
  dimensionWrites.push(row);
  const rows = writesByStyle.get(style) ?? [];
  rows.push(row);
  writesByStyle.set(style, rows);
}
function dimensionWriteEvidence() {
  if (!dimensionWrites.length) return undefined;
  return { writes: dimensionWrites.map((row) => ({ ...row })), truncated: dimensionWritesTruncated };
}
function patchCssomWrites(prototype, names, sheetOf) {
  if (!prototype) return;
  for (const name of names) {
    const descriptor = Object.getOwnPropertyDescriptor(prototype, name);
    if (descriptor && typeof descriptor.value === 'function') {
      const original = descriptor.value;
      Object.defineProperty(prototype, name, {
        ...descriptor,
        value(...args) {
          markCssomModified(sheetOf(this));
          const result = original.apply(this, args);
          if (name === 'setProperty') recordDimensionWrite(this, args[0], args[1]);
          return result;
        },
      });
    } else if (descriptor && typeof descriptor.set === 'function') {
      const originalSet = descriptor.set;
      Object.defineProperty(prototype, name, {
        ...descriptor,
        set(value) {
          markCssomModified(sheetOf(this));
          originalSet.call(this, value);
        },
      });
    }
  }
}
function installCssomWriteTracking() {
  try {
    patchCssomWrites(window.CSSStyleSheet?.prototype, ['insertRule', 'deleteRule', 'addRule', 'removeRule', 'replace', 'replaceSync'], (sheet) => sheet);
    patchCssomWrites(window.CSSStyleRule?.prototype, ['selectorText'], sheetOfRule);
    patchCssomWrites(window.CSSGroupingRule?.prototype, ['insertRule', 'deleteRule'], sheetOfRule);
    patchCssomWrites(window.CSSMediaRule?.prototype, ['insertRule', 'deleteRule'], sheetOfRule);
    // A rule's style shares its classes with element inline styles; writes to an inline
    // style have no parent rule and mark nothing.
    const styleSheetOf = (style) => sheetOfRule(style?.parentRule);
    for (const prototype of [window.CSSStyleProperties?.prototype, window.CSSStyleDeclaration?.prototype]) {
      if (!prototype) continue;
      const setters = Object.getOwnPropertyNames(prototype)
        .filter((name) => typeof Object.getOwnPropertyDescriptor(prototype, name)?.set === 'function');
      patchCssomWrites(prototype, [...setters, 'setProperty', 'removeProperty'], styleSheetOf);
    }
  } catch (error) {
    missingBrowserApis.push(`CSSOM write tracking: ${error instanceof Error ? error.message : String(error)}`);
  }
}
installCssomWriteTracking();

// Form-control IDL state changes selector matching without any mutation record:
// property writes such as `input.checked = true` are not attribute writes. Patch the
// setters whose settled state the runtime records. A write that leaves the state
// unchanged cannot change matching, so it does not advance the clock.
function installControlStateTracking() {
  try {
    const patchControlSetter = (prototype, name) => {
      if (!prototype) return;
      const descriptor = Object.getOwnPropertyDescriptor(prototype, name);
      if (!descriptor || typeof descriptor.set !== 'function' || typeof descriptor.get !== 'function') return;
      const originalSet = descriptor.set;
      const originalGet = descriptor.get;
      Object.defineProperty(prototype, name, {
        ...descriptor,
        set(value) {
          const before = originalGet.call(this);
          originalSet.call(this, value);
          if (!Object.is(originalGet.call(this), before)) {
            noteControlStateChange();
          }
        },
      });
    };
    const input = window.HTMLInputElement?.prototype;
    for (const name of ['checked', 'indeterminate', 'value']) {
      patchControlSetter(input, name);
    }
    patchControlSetter(window.HTMLTextAreaElement?.prototype, 'value');
    patchControlSetter(window.HTMLSelectElement?.prototype, 'selectedIndex');
    patchControlSetter(window.HTMLOptionElement?.prototype, 'selected');
  } catch (error) {
    missingBrowserApis.push(`control-state write tracking: ${error instanceof Error ? error.message : String(error)}`);
  }
}
installControlStateTracking();

// Initial inline-sheet evidence is captured before application code runs. CSSOM
// serialization is compared with the settled serialization so runtime mutations are
// evidence rather than guesses. The raw source range is best-effort provenance used
// only to replace the corresponding map-time rules when the sheet changed.
const initialStyleEvidence = new WeakMap();
function captureInitialStyles() {
  let initialStyleSearchIndex = 0;
  for (const node of window.document.querySelectorAll('style')) {
    if (!stylesheetOwner(node)) continue;
    const textContent = node.textContent ?? '';
    let sourceStartByte;
    let sourceEndByte;
    if (textContent) {
      const start = html.indexOf(textContent, initialStyleSearchIndex);
      if (start >= 0) {
        const end = start + textContent.length;
        initialStyleSearchIndex = end;
        sourceStartByte = Buffer.byteLength(html.slice(0, start), 'utf8');
        sourceEndByte = Buffer.byteLength(html.slice(0, end), 'utf8');
      }
    }
    const initialSheet = node.sheet ?? null;
    const evidence = styleElementEvidence(node, initialSheet);
    initialStyleEvidence.set(node, {
      cssText: evidence.status === 'readable' ? evidence.cssText : undefined,
      textContent,
      baseURI: node.baseURI,
      sourceStartByte,
      sourceEndByte,
    });
  }
}
captureInitialStyles();

function define(name, value) {
  try {
    Object.defineProperty(window, name, { value, configurable: true, writable: true });
  } catch {
    try { window[name] = value; } catch { recordMissingBrowserApi(name); }
  }
}

// A getter on an absent global makes `name in window` true before the first
// read. Observe misses below Window.prototype instead. Delegate to jsdom's
// named properties object so element IDs and inherited properties still win.
// The realm's Window, Window.prototype and EventTarget.prototype keep their
// identities, and installing a polyfill needs no special setter.
function installMissingBrowserApiProbes() {
  const catalog = new Set(browserWindowApiCatalog.globals.filter(name => !(name in window)));
  const prototype = window.Window.prototype;
  const namedProperties = Object.getPrototypeOf(prototype);
  Object.setPrototypeOf(prototype, new Proxy(namedProperties, {
    has(target, name) {
      const present = Reflect.has(target, name);
      if (!present && catalog.has(name)) recordMissingBrowserApi(name);
      return present;
    },
    get(target, name, receiver) {
      const value = Reflect.get(target, name, receiver);
      if (value === undefined && catalog.has(name) && !Reflect.has(target, name)) {
        recordMissingBrowserApi(name);
      }
      return value;
    },
  }));
}

// WebIDL interface attribute facts, resolved from mixins at generation time.
// An assignment to an accessor the standard defines but this runtime lacks
// otherwise becomes a silent expando. Installing a recording setter makes the
// write observable evidence instead. The setter is non-enumerable and adds no
// getter, so reads keep their previous undefined result; it never stores the
// value, because the runtime cannot honor the accessor's behavior. Where the
// runtime has a real implementation anywhere on the prototype chain, the
// closer implementation always wins and no probe is installed.
// The probe is observation-only: the write must behave exactly as it would
// have without the probe, so the value becomes an ordinary own data property
// that shadows the probe accessor on this instance from then on. One recording
// per instance is enough because missingBrowserApis is a name set.
function recordAccessorWrite(receiver, interfaceName, name, value) {
  Object.defineProperty(receiver, name, {
    configurable: true,
    enumerable: true,
    writable: true,
    value,
  });
  recordMissingBrowserApi(`${interfaceName}.${name}`);
}

function installMissingAccessorProbes() {
  for (const [interfaceName, facts] of Object.entries(webidlAccessorCatalog.interfaces)) {
    const prototype = window[interfaceName]?.prototype;
    if (!prototype || typeof prototype !== 'object') continue;
    // Only readwrite attributes are probed. A write to a readwrite accessor the
    // runtime lacks is how application code depends on the missing feature.
    // Readonly attributes are excluded on purpose: in the reference browser
    // their writes never take effect, and inside this runtime their values are
    // established by the platform implementations themselves — constructor
    // instance state, conditionally installed secure-context members — so
    // intercepting them would both corrupt the implementations and report
    // evidence no application write produced.
    const members = (facts.attributes ?? []).map((name) => [name, false]);
    for (const [name, readonly] of members) {
      try {
        let owner;
        let descriptor;
        for (let cursor = prototype; cursor && !descriptor; cursor = Object.getPrototypeOf(cursor)) {
          const own = Object.getOwnPropertyDescriptor(cursor, name);
          if (own) {
            owner = cursor;
            descriptor = own;
          }
        }
        if (descriptor) {
          if (typeof descriptor.set === 'function' || 'value' in descriptor) continue;
          if (readonly && typeof descriptor.get === 'function') continue;
          // A readwrite accessor the runtime answers only halfway still drops
          // writes silently. Keep the real getter and record the writes.
          if (!descriptor.configurable) {
            recordMissingBrowserApi(`${interfaceName}.${name}`);
            continue;
          }
          Object.defineProperty(owner, name, {
            configurable: true,
            enumerable: descriptor.enumerable ?? false,
            get: descriptor.get,
            set(value) {
              recordAccessorWrite(this, interfaceName, name, value);
            },
          });
          continue;
        }
        Object.defineProperty(prototype, name, {
          configurable: true,
          enumerable: false,
          set(value) {
            recordAccessorWrite(this, interfaceName, name, value);
          },
        });
      } catch (error) {
        missingBrowserApis.push(`accessor probe ${interfaceName}.${name}: ${error instanceof Error ? error.message : String(error)}`);
      }
    }
  }
}

// Deterministic clock and randomness inside the vm context.
let virtualNow = 0;
let clockReads = 0;
let randomReads = 0;
const readClockInstant = () => {
  clockReads += 1;
  return state.virtualClock === true ? fixedNow + virtualNow : fixedNow;
};
const onRandomRead = () => {
  randomReads += 1;
};
const { nextUint32: seededUint32, random: seededRandom } = createSeededPrng(seed, {
  onRandom: onRandomRead,
});
const deterministicMath = Object.create(Math);

const baseCrypto = globalThis.crypto ?? window.crypto ?? null;
const deterministicCrypto = createDeterministicCrypto(baseCrypto, seededUint32, {
  TypeErrorCtor: window.TypeError,
  DOMExceptionCtor: window.DOMException,
  onRandom: onRandomRead,
});
function installDeterministicGlobals() {
  define('Date', fixedDate(window.Date, readClockInstant));
  deterministicMath.random = seededRandom;
  define('Math', deterministicMath);
  define('crypto', deterministicCrypto);
}
installDeterministicGlobals();

// Virtual timers inside the application context. The host event loop stays real;
// application-visible callbacks are queued and drained in increasing virtual time.
let nextTimerId = 1;

const virtualTimers = new Map();
// The screen is settled once the document has been quiet for SETTLE_QUIET_MS of virtual
// time. A timer still pending at that moment changes the document at a time a reader may
// or may not have reached (an auto-hide delay, a carousel interval). That due time is an
// execution-state dimension: the default output is the combined final document with
// time-dependent unknowns, and a bounded set of exact virtual times is offered with
// `time:` provenance.
const SETTLE_QUIET_MS = 500;
// Time-state work is bounded twice: by the number of offered states (including settle)
// and by the virtual horizon after settle. Anything past either bound is explicit
// unknown metadata rather than a guessed screen.
const TIME_STATE_MAX_COUNT = 8;
const TIME_STATE_HORIZON_MS = 10000;
const MAX_DISTANT_TIMER_DEPTH = 512;
let runningTimeDependentCallback = false;
// The callback function a virtual timer is running, through its microtask checkpoint.
let runningTimerCallback = null;
let runningAnimationFrame = false;
// HTML "update the rendering" runs the scroll steps (which fire `scroll`) before it runs
// the animation frame callbacks, and the callback map is read at that later step. A frame
// requested while a viewport `scroll` event is dispatched therefore runs in the same
// rendering update, before that frame is painted: it is part of the scroll's own frame,
// not a later time state a reader may or may not reach.
let dispatchingViewportScroll = false;
function setDispatchingViewportScroll(dispatching) {
  dispatchingViewportScroll = dispatching;
}
// The viewport sweep moves the viewport so viewport intersection observers receive
// entries for the whole measured document. The `scroll` events it fires are a side
// effect of that mechanism: a reader at the initial position never fires them. A task
// scheduled while such an event is dispatched, and the tasks it schedules in turn, can
// still change the document, so their mutations stay time-dependent, but their due
// times are not time states of the page. Intersection callbacks are not covered.
let sweepScrollDispatch = false;
function setSweepScrollDispatch(dispatching) {
  sweepScrollDispatch = dispatching;
}
let runningSweepInduced = false;
let runningCallbackStateTime = null;
// A timer can reschedule itself through a fresh closure, a posted message
// or a microtask. Follow the chain, not callback identity. Only count new
// delays longer than the entire state horizon after settle, preserving
// pre-scheduled one-shots and zero-delay continuations at the same time.
let distantTimerDepth = 0;
// The virtual time of the last change to any input the style system reads: a document
// mutation, a form-control IDL state change or a CSSOM write. The document is quiet —
// and can settle — once no such input has changed for SETTLE_QUIET_MS.
let lastMutationTime = 0;
function noteStyleInputChange() {
  lastMutationTime = virtualNow;
}
function advanceVirtualTime(time) {
  virtualNow = Math.max(virtualNow, time);
}
let settleTime = null;
function settleAfterQuiet() {
  settleTime = lastMutationTime + SETTLE_QUIET_MS;
}
const requestedExecutionTime = state.executionTime && typeof state.executionTime === 'object' ? state.executionTime : { selection: 'combined' };
const requestedSettleState = requestedExecutionTime.selection === 'settle';
const requestedTimeMs = (() => {
  if (requestedExecutionTime.selection !== 'time') return null;
  const value = Number(requestedExecutionTime.timeMs);
  return Number.isFinite(value) && value >= 0 ? Math.round(value) : null;
})();
const postSettleStateTimes = new Set();
let timeStateBeyondHorizon = false;
function markTimeStateBeyondHorizon() {
  timeStateBeyondHorizon = true;
}
function notePostSettleTime(stateTime) {
  if (settleTime === null || typeof stateTime !== 'number' || stateTime <= settleTime) return;
  if (stateTime - settleTime > TIME_STATE_HORIZON_MS) {
    markTimeStateBeyondHorizon();
    return;
  }
  postSettleStateTimes.add(stateTime);
}

function executionTimeStateId(kind, timeMs) {
  return kind === 'settle' ? 'settle' : `t${timeMs}`;
}
function executionTimeProvenance(kind, timeMs) {
  return kind === 'settle' ? 'time:settle' : `time:t${timeMs}`;
}
let selectedTimeSnapshot = null;
// Evaluate DOM identity while the selected nodes are still connected.
// A later callback may replace them with identical markup, change URL
// history, or register a router after the selected time.
function documentRouting(outputLocation) {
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
  // Editors can subscribe to fragment changes for document state. A listener
  // alone cannot displace a route-specific document with matching URL history.
  const currentContent = originalContent ? documentContent() : null;
  const retainedHeading = retainsHeadings(originalContent, currentContent);
  const retainedMappedContent = currentContent && originalContent.main === currentContent.main &&
    retainedHeading && originalContent.text === currentContent.text &&
    originalContent.title === currentContent.title && shellHasInitialMarkup && shellInlineScriptData > 0 &&
    shellModuleScripts > 0 && moduleCache.size > 0 && !moduleError && !uncaughtErrors.length;
  const unchangedAddress = outputLocation.href === baseUrl && !routingEvidence.initialHash &&
    !settledHash && !observedFragmentChange && !routingEvidence.hashHistoryCalls;
  const retainedBody = Boolean(mountedBody && !moduleError && !uncaughtErrors.length &&
    retainsMountedBody());
  const retainedMappedPath = unchangedAddress && (retainedMappedContent || retainedBody) && !routingEvidence.pathHistoryCalls;
  const retainedDocumentPath = unchangedAddress &&
    ((state.archivedRoute === routingEvidence.initialPathname && routingEvidence.pathHistoryCalls > 0) ||
     (retainedMappedPath && hashEvidenceCount > 0));
  const observedRoutingMode = retainedDocumentPath ? 'path'
    : hashEvidenceCount > 0 ? 'hash' : (pathEvidenceCount > 0 ? 'path' : 'unresolved');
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
    hashRouteChanged,
  };
}

function captureExecutionTimeSnapshot(kind, timeMs) {
  const media = serializeMediaEvidence();
  const snapshot = {
    id: executionTimeStateId(kind, timeMs),
    kind,
    timeMs,
    afterSettleMs: kind === 'settle' || settleTime === null ? 0 : Math.max(0, timeMs - settleTime),
    // Animations and transitions can only start or change when an input the style
    // system reads changes: a document mutation, a form-control IDL state change
    // or a CSSOM write (or the initial parse). The quiet window ending at this
    // capture is the proven minimum age of every effect visible in it.
    quietMs: Math.max(0, timeMs - lastMutationTime),
    provenance: executionTimeProvenance(kind, timeMs),
    settledUrl: window.location?.href ?? baseUrl,
    location: {
      href: window.location.href,
      pathname: window.location.pathname,
      search: window.location.search,
      hash: window.location?.hash ?? '',
    },
    html: window.document.documentElement.outerHTML,
    elementCount: countDocumentElements(),
    scriptAnimationCount,
    scriptEffects: scriptEffects(),
    images: media.images,
    canvases: collectCanvases(),
    tree: serializeDocumentTree(true),
    documentMutations: documentMutationEvidence(),
    routing: documentRouting(window.location),
    mount: mountEvidence(),
    // The network ledgers are append-only. Storage entries aggregate
    // repeated reads in place, so copy their counters at this instant.
    network: {
      answered: network.answered.slice(),
      failed: network.failed.slice(),
      pending: network.pending.slice(),
    },
    storageReads: runtimeStorageReads.map(entry => ({ ...entry })),
    stylesheets: collectStylesheets(),
    fontFaces: fontFaceEvidence(),
    measurementReadCount,
    measurementReadsTruncated,
    measurementReads: measurementReads.slice(),
    viewportScrollReads: { ...viewportScrollReads },
    rectangleMisses: { ...rectangleMisses },
    intersections: intersectionEvidence(),
    dimensionWrites: dimensionWriteEvidence(),
    nonFiniteAnswers: { ...nonFiniteLayoutAnswers, apis: { ...nonFiniteLayoutAnswers.apis } },
    pendingResizes,
    deliverySnapshot,
    unresolvedScrolls,
    elementScrollMoved: hasElementScroll,
    boxLookupCount,
    boxLookups: settledBoxLookups(),
  };
  selectedTimeSnapshot = snapshot;
}
async function captureRequestedTimeSnapshot(kind, timeMs) {
  const selected = kind === 'settle'
    ? requestedSettleState || requestedTimeMs === timeMs
    : kind === 'time' && timeMs === requestedTimeMs;
  if (!selected) return;
  await hostTaskBoundary();
  captureExecutionTimeSnapshot(kind, timeMs);
}

// A browser performs a microtask checkpoint after each task and empties that
// queue before choosing the next task. Yielding to a host task boundary is the
// executor's deterministic way to observe that the host microtask queue has
// emptied; the application never receives access to the host task source itself.
function hostTaskBoundary() {
  return new Promise((resolve) => setImmediate(resolve));
}
const TASK_KIND_TIMER = 'timer';
const TASK_KIND_ANIMATION_FRAME = 'animation-frame';
const TASK_KIND_MESSAGE = 'message';
const TASK_KIND_SCHEDULER_DELAY = 'scheduler-delay';
const TASK_KIND_SCHEDULER = 'scheduler';
const TASK_KIND_IDLE = 'idle';
const TASK_KIND_IDLE_TIMEOUT = 'idle-timeout';
const TASK_PRIORITY_BACKGROUND = 0;
const TASK_PRIORITY_USER_VISIBLE = 2;
const TASK_PRIORITY_USER_BLOCKING = 4;
// The idle callback specification lets the user agent decide when an idle
// period starts, capped at 50 ms. This executor uses a deterministic policy:
// idle work starts only when no non-idle virtual task is runnable and the next
// non-idle task is at least one full capped idle period away (or absent).
const IDLE_PERIOD_CAP_MS = 50;
let runningMessageTarget = null;
function beginVirtualTask(task) {
  runningTimeDependentCallback = !task.scrollFrame && settleTime !== null && virtualNow >= settleTime;
  runningAnimationFrame = Boolean(task.animationFrame);
  runningCallbackStateTime = typeof task.stateTime === 'number' ? task.stateTime : virtualNow;
  runningSweepInduced = Boolean(task.sweepInduced);
  distantTimerDepth = task.distantTimerDepth;
  runningTimerCallback = task.callback;
  runningMessageTarget = task.messageTarget;
}
function endVirtualTask() {
  runningTimeDependentCallback = false;
  runningAnimationFrame = false;
  distantTimerDepth = 0;
  runningCallbackStateTime = null;
  runningSweepInduced = false;
  runningTimerCallback = null;
  runningMessageTarget = null;
}

function virtualTaskPriority(task) {
  return typeof task.priority === 'function' ? task.priority() : task.priority ?? TASK_PRIORITY_USER_VISIBLE;
}
// Map traversal is enqueue order. Keep the first equal-priority candidate:
// an interval keeps its cancellation ID when it rejoins the back of the queue.
function preferSameTimeTask(best, id, task) {
  const priority = virtualTaskPriority(task);
  if (!best || priority > best.priority) {
    return { id, timer: task, priority };
  }
  return best;
}
function chooseVirtualTask() {
  let due = null;
  let idle = null;
  let earliestIdleBlocker = Infinity;
  for (const [id, task] of virtualTimers) {
    if (task.kind === TASK_KIND_IDLE) {
      if (!idle) idle = { id, timer: task, priority: virtualTaskPriority(task) };
      continue;
    }
    if (task.time <= virtualNow) due = preferSameTimeTask(due, id, task);
    if (task.idleBlocks !== false && task.time > virtualNow) earliestIdleBlocker = Math.min(earliestIdleBlocker, task.time);
  }
  if (due) return due;
  if (idle && earliestIdleBlocker - virtualNow >= IDLE_PERIOD_CAP_MS) return idle;

  let future = null;
  for (const [id, task] of virtualTimers) {
    if (task.kind === TASK_KIND_IDLE) continue;
    const priority = virtualTaskPriority(task);
    if (!future
      || task.time < future.timer.time
      || (task.time === future.timer.time && priority > future.priority)) {
      future = { id, timer: task, priority };
    }
  }
  return future;
}
function enqueueVirtualTask(callback, options = {}) {
  if (typeof callback !== 'function') return 0;
  const id = nextTimerId++;
  const ms = Math.max(0, Number(options.delay) || 0);
  const time = virtualNow + ms;
  // A zero-delay task continues the callback that scheduled it. Its state time is the
  // originating callback's time, recursively; a positive delay starts a time of its own.
  const stateTime = ms === 0 && runningCallbackStateTime !== null ? runningCallbackStateTime : time;
  virtualTimers.set(id, {
    callback,
    args: options.args ?? [],
    time,
    stateTime,
    repeat: Boolean(options.repeat),
    interval: ms,
    animationFrame: Boolean(options.animationFrame),
    recurring: Boolean(options.recurring),
    distantTimerDepth: distantTimerDepth + Number(ms > TIME_STATE_HORIZON_MS &&
      settleTime !== null && runningCallbackStateTime !== null &&
      runningCallbackStateTime - settleTime > TIME_STATE_HORIZON_MS),
    scrollFrame: Boolean(options.scrollFrame),
    sweepInduced: (sweepScrollDispatch && dispatchingViewportScroll) || runningSweepInduced,
    kind: options.kind ?? TASK_KIND_TIMER,
    priority: options.priority ?? TASK_PRIORITY_USER_VISIBLE,
    messageTarget: options.messageTarget ?? null,
    idleBlocks: options.idleBlocks !== false,
  });
  return id;
}
function scheduleVirtual(callback, delay, args, repeat, animationFrame = false) {
  // A frame requested from a frame callback continues an animation loop, and a
  // timer that schedules its own callback again continues a timer loop: both are
  // recurring work, the same as an interval.
  const scrollFrame = animationFrame && dispatchingViewportScroll && !runningAnimationFrame;
  const recurring = repeat
    || (animationFrame && runningAnimationFrame)
    || (!animationFrame && runningTimerCallback !== null && runningTimerCallback === callback);
  return enqueueVirtualTask(callback, {
    delay,
    args,
    repeat,
    animationFrame,
    recurring,
    scrollFrame,
    kind: animationFrame ? TASK_KIND_ANIMATION_FRAME : TASK_KIND_TIMER,
  });
}
function cancelVirtualTask(id, kinds) {
  const task = virtualTimers.get(id);
  if (task && kinds.includes(task.kind)) virtualTimers.delete(id);
}
// Window timer delays and handles are Web IDL signed longs. Convert once,
// before computing the due time. Other task sources have their own clocks.
function timerLong(value) {
  return value | 0;
}
function installTimers() {
  define('setTimeout', (callback, delay, ...args) => scheduleVirtual(callback, timerLong(delay), args, false));
  define('setInterval', (callback, delay, ...args) => scheduleVirtual(callback, timerLong(delay), args, true));
  define('clearTimeout', (id) => cancelVirtualTask(timerLong(id), [TASK_KIND_TIMER]));
  define('clearInterval', (id) => cancelVirtualTask(timerLong(id), [TASK_KIND_TIMER]));
  define('requestAnimationFrame', (callback) => scheduleVirtual(callback, 16, [], false, true));
  define('cancelAnimationFrame', (id) => cancelVirtualTask(id, [TASK_KIND_ANIMATION_FRAME]));
}
installTimers();

// The DOM reflects dialog.open but lacks the non-modal close algorithm.
// Closing an already closed dialog is common during initial rendering.
const dialogPrototype = window.HTMLDialogElement?.prototype;
function installDialogClose() {
  if (dialogPrototype && typeof dialogPrototype.close !== 'function') {
    const open = Object.getOwnPropertyDescriptor(dialogPrototype, 'open').get;
    const values = new WeakMap();
    const pendingToggle = new WeakMap();
    const dialogTask = { kind: 'dialog' };
    function closingToggle(type) {
      const init = { oldState: 'open', newState: 'closed', source: null };
      return typeof window.ToggleEvent === 'function'
        ? new window.ToggleEvent(type, init)
        : Object.assign(new window.Event(type), init);
    }
    if (!('returnValue' in dialogPrototype)) {
      Object.defineProperty(dialogPrototype, 'returnValue', {
        configurable: true,
        enumerable: true,
        get() {
          open.call(this);
          return values.get(this) ?? '';
        },
        set(value) {
          open.call(this);
          values.set(this, `${value}`);
        },
      });
    }
    Object.defineProperty(dialogPrototype, 'close', {
      configurable: true,
      enumerable: true,
      writable: true,
      value: function close(result = undefined) {
        const value = result === undefined ? undefined : `${result}`;
        if (!open.call(this)) return;
        this.dispatchEvent(closingToggle('beforetoggle'));
        if (!open.call(this)) return;
        // Coalesce only the pending toggle for this dialog. Each completed
        // close still dispatches its own event on the virtual task queue.
        const previous = pendingToggle.get(this);
        if (previous !== undefined) virtualTimers.delete(previous);
        pendingToggle.set(this, enqueueVirtualTask(() => {
          pendingToggle.delete(this);
          this.dispatchEvent(closingToggle('toggle'));
        }, dialogTask));
        this.removeAttribute('open');
        if (value !== undefined) this.returnValue = value;
        enqueueVirtualTask(() => this.dispatchEvent(new window.Event('close')), dialogTask);
      },
    });
  }
}
installDialogClose();

// Only an explicit, source-bound presentation edge can request activation.
// Dispatch the real control, never interpret its handler or infer an open state.
function mappedDialogActivation(binding) {
  if (!documentScriptsMode || !binding) return null;
  if (createHash('sha256').update(html).digest('hex') !== binding.sha256) return null;
  const doc = window.document;
  const at = (element, offset) => {
    const location = dom.nodeLocation(element);
    return location && Buffer.byteLength(html.slice(0, location.startOffset)) === offset;
  };
  const target = doc.getElementById(binding.id);
  const triggers = [...doc.querySelectorAll('button[aria-controls]')].filter(button =>
    button.getAttribute('aria-controls') === binding.id && at(button, binding.trigger));
  if (!(target instanceof window.HTMLDialogElement) || target.open || !at(target, binding.target)
      || triggers.length !== 1 || [...doc.querySelectorAll('[id]')].filter(e => e.id === binding.id).length !== 1) return null;
  const [button] = triggers;
  let modal = false;
  let activated = false;
  let previous;
  const focusable = 'button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), a[href], [tabindex]';
  // Model only this document's single modal transition. Compositing, focus
  // traversal and inertness outside the dialog remain explicitly unverified.
  const nativeModal = typeof dialogPrototype.showModal === 'function';
  if (!nativeModal) {
    Object.defineProperty(dialogPrototype, 'showModal', {
      configurable: true, writable: true,
      value: function showModal() {
        if (this !== target || !this.isConnected || (this.open && !modal))
          throw new window.DOMException('Unsupported dialog state', 'InvalidStateError');
        if (this.open) return;
        const init = { oldState: 'closed', newState: 'open', cancelable: true };
        const event = typeof window.ToggleEvent === 'function' ? new window.ToggleEvent('beforetoggle', init)
          : Object.assign(new window.Event('beforetoggle', init), { oldState: 'closed', newState: 'open' });
        if (!this.dispatchEvent(event) || this.open || !this.isConnected) return;
        previous = doc.activeElement;
        this.open = true;
        modal = true;
        (this.querySelector('[autofocus]') ?? this.querySelector(focusable) ?? this).focus();
      },
    });
    target.addEventListener('close', () => {
      modal = false;
      if (previous?.isConnected) previous.focus();
    });
    doc.addEventListener('keydown', event => {
      if (modal && target.open && event.key === 'Escape' && !event.defaultPrevented &&
          target.dispatchEvent(new window.Event('cancel', { cancelable: true }))) target.close();
    });
    doc.addEventListener('click', event => {
      if (modal && target.open && !target.contains(event.target)) {
        event.preventDefault();
        event.stopImmediatePropagation();
      }
    }, true);
  }
  return {
    activate() {
      if (target.open || !button.isConnected || button.disabled || button.closest('[inert],[hidden]') ||
          button.getAttribute('aria-controls') !== target.id) return;
      button.focus();
      button.click();
      activated = target.open && (nativeModal ? target.matches(':modal') : modal);
    },
    evidence() {
      return activated && target.open && target.isConnected && target.id === binding.id &&
        doc.getElementById(binding.id) === target ? binding : undefined;
    },
  };
}
const mappedDialog = mappedDialogActivation(state._duiDialog);

let popoverSupport;
function installPopovers() {
  popoverSupport = installPopoverSupport(window, {
    enqueueTask: (callback) => enqueueVirtualTask(callback, { kind: 'popover-toggle' }),
    cancelTask: (id) => virtualTimers.delete(id),
    markVisibilityChanged: noteControlStateChange,
    defineGlobal: define,
  });
}
installPopovers();

// Posted messages are tasks on the same virtual event loop as timers. They are
// deliberately implemented here rather than bridged to Node's MessageChannel:
// host task ordering is nondeterministic relative to the virtual clock.
function normalizeTransferList(value) {
  if (value == null) return [];
  if (typeof value !== 'string' && typeof value[Symbol.iterator] === 'function') return Array.from(value);
  if (typeof value === 'object' && value.transfer !== undefined) return normalizeTransferList(value.transfer);
  return [];
}
function cloneMessagePayload(message, transfer) {
  return globalThis.structuredClone(message, transfer.length ? { transfer } : undefined);
}
function enqueuePostedMessage(target, event, isCancelled = () => false) {
  enqueueVirtualTask(() => {
    if (!isCancelled()) target.dispatchEvent(event);
  }, {
    kind: TASK_KIND_MESSAGE,
    priority: TASK_PRIORITY_USER_VISIBLE,
    recurring: runningMessageTarget === target,
    messageTarget: target,
  });
}

const messagePortConstructionToken = Symbol('sandbox-message-port');
const messagePortStates = new WeakMap();
function requireMessagePort(port) {
  const state = messagePortStates.get(port);
  if (!state) throw new TypeError("Illegal invocation");
  return state;
}
function messageEventForPort(packet) {
  return new window.MessageEvent('message', {
    data: packet.data,
    ports: packet.ports,
    origin: '',
    lastEventId: '',
    source: null,
  });
}
function enqueuePortMessage(port, packet) {
  enqueuePostedMessage(port, messageEventForPort(packet), () => requireMessagePort(port).closed);
}
class SandboxMessagePort extends window.EventTarget {
  constructor(token) {
    if (token !== messagePortConstructionToken) throw new TypeError('Illegal constructor');
    super();
    messagePortStates.set(this, {
      entangled: null,
      started: false,
      closed: false,
      pending: [],
      onmessage: null,
      onmessageerror: null,
    });
  }
  postMessage(message, transferOrOptions) {
    const state = requireMessagePort(this);
    if (state.closed) return;
    const target = state.entangled;
    if (!target) return;
    const targetState = requireMessagePort(target);
    if (targetState.closed) return;
    const transfer = normalizeTransferList(transferOrOptions);
    const packet = {
      data: cloneMessagePayload(message, transfer),
      ports: [],
    };
    if (targetState.started) enqueuePortMessage(target, packet);
    else targetState.pending.push(packet);
  }
  start() {
    const state = requireMessagePort(this);
    if (state.closed || state.started) return;
    state.started = true;
    const pending = state.pending;
    state.pending = [];
    for (const packet of pending) enqueuePortMessage(this, packet);
  }
  close() {
    const state = requireMessagePort(this);
    if (state.closed) return;
    state.closed = true;
    state.pending = [];
    const other = state.entangled;
    state.entangled = null;
    if (other) {
      const otherState = messagePortStates.get(other);
      if (otherState?.entangled === this) otherState.entangled = null;
    }
  }
  get onmessage() {
    return requireMessagePort(this).onmessage;
  }
  set onmessage(handler) {
    const state = requireMessagePort(this);
    if (state.onmessage) this.removeEventListener('message', state.onmessage);
    state.onmessage = typeof handler === 'function' ? handler : null;
    if (state.onmessage) this.addEventListener('message', state.onmessage);
    this.start();
  }
  get onmessageerror() {
    return requireMessagePort(this).onmessageerror;
  }
  set onmessageerror(handler) {
    const state = requireMessagePort(this);
    if (state.onmessageerror) this.removeEventListener('messageerror', state.onmessageerror);
    state.onmessageerror = typeof handler === 'function' ? handler : null;
    if (state.onmessageerror) this.addEventListener('messageerror', state.onmessageerror);
  }
}
class SandboxMessageChannel {
  constructor() {
    const port1 = new SandboxMessagePort(messagePortConstructionToken);
    const port2 = new SandboxMessagePort(messagePortConstructionToken);
    messagePortStates.get(port1).entangled = port2;
    messagePortStates.get(port2).entangled = port1;
    Object.defineProperty(this, 'port1', { value: port1, enumerable: true });
    Object.defineProperty(this, 'port2', { value: port2, enumerable: true });
  }
}

function windowPostMessageSyntaxError() {
  return new window.DOMException(
    "Failed to execute 'postMessage' on 'Window': The target origin provided is invalid.",
    'SyntaxError',
  );
}
function sandboxWindowPostMessage(message, targetOriginOrOptions, transfer) {
  let targetOrigin = '/';
  let transferInput = transfer;
  if (targetOriginOrOptions !== undefined) {
    if (targetOriginOrOptions !== null && typeof targetOriginOrOptions === 'object' && !Array.isArray(targetOriginOrOptions)) {
      targetOrigin = targetOriginOrOptions.targetOrigin ?? '/';
      transferInput = targetOriginOrOptions.transfer;
    } else {
      targetOrigin = targetOriginOrOptions;
    }
  }
  targetOrigin = String(targetOrigin);
  if (targetOrigin !== '*' && targetOrigin !== '/') {
    let origin;
    try {
      origin = new URL(targetOrigin).origin;
    } catch {
      throw windowPostMessageSyntaxError();
    }
    if (origin === 'null') throw windowPostMessageSyntaxError();
    if (origin !== window.location.origin) return;
  }
  const transferList = normalizeTransferList(transferInput);
  const event = new window.MessageEvent('message', {
    data: cloneMessagePayload(message, transferList),
    origin: window.location.origin,
    source: window,
    ports: [],
    lastEventId: '',
  });
  enqueuePostedMessage(window, event);
}
function installMessaging() {
  define('MessagePort', SandboxMessagePort);
  define('MessageChannel', SandboxMessageChannel);
  define('postMessage', sandboxWindowPostMessage);
}
installMessaging();

// Idle callbacks use the same virtual clock. The deterministic idle-period
// policy above is deliberately conservative: short gaps before already queued
// work stay busy. A timeout does not by itself prevent a normal idle period,
// but it caps that period's deadline and remains a hard virtual-time bound.
const idleCallbackHandles = new Map();
class SandboxIdleDeadline {
  constructor(deadline, didTimeout) {
    this._deadline = deadline;
    this._didTimeout = didTimeout;
  }
  timeRemaining() {
    return Math.max(0, this._deadline - virtualNow);
  }
  get didTimeout() {
    return this._didTimeout;
  }
}
function finishIdleHandle(handle) {
  handle.finished = true;
  idleCallbackHandles.delete(handle.idleId);
  if (handle.timeoutId !== null) virtualTimers.delete(handle.timeoutId);
}
function runIdleCallback(handle, deadline) {
  if (handle.finished || handle.cancelled) return;
  finishIdleHandle(handle);
  // Idle callbacks run with background scheduling state, so a scheduler.yield()
  // continuation posted directly by one is a background continuation.
  const previousSchedulerState = runningSchedulerState;
  setRunningSchedulerState({ prioritySource: 'background', abortSource: null });
  try {
    handle.callback(deadline);
  } finally {
    setRunningSchedulerState(previousSchedulerState);
  }
}
function sandboxRequestIdleCallback(callback, options = {}) {
  ensureSchedulerContinuationTracking();
  if (typeof callback !== 'function') {
    throw new TypeError("Failed to execute 'requestIdleCallback' on 'Window': parameter 1 is not of type 'Function'.");
  }
  const timeout = options?.timeout === undefined ? null : Number(options.timeout);
  if (timeout !== null && (!Number.isFinite(timeout) || timeout < 0)) {
    throw new TypeError("Failed to execute 'requestIdleCallback' on 'Window': The provided timeout is invalid.");
  }
  const handle = {
    callback,
    idleId: null,
    timeoutId: null,
    cancelled: false,
    finished: false,
  };
  handle.idleId = enqueueVirtualTask(() => {
    if (handle.cancelled || handle.finished) return;
    const nextDeadlineTime = earliestIdleDeadlineTaskTime();
    const deadline = Math.min(virtualNow + IDLE_PERIOD_CAP_MS, nextDeadlineTime);
    runIdleCallback(handle, new SandboxIdleDeadline(deadline, false));
  }, {
    kind: TASK_KIND_IDLE,
    priority: -1,
    idleBlocks: false,
  });
  idleCallbackHandles.set(handle.idleId, handle);
  if (timeout !== null && timeout > 0) {
    handle.timeoutId = enqueueVirtualTask(() => {
      if (handle.cancelled || handle.finished) return;
      virtualTimers.delete(handle.idleId);
      runIdleCallback(handle, new SandboxIdleDeadline(virtualNow, true));
    }, {
      kind: TASK_KIND_IDLE_TIMEOUT,
      delay: timeout,
      priority: TASK_PRIORITY_BACKGROUND,
      idleBlocks: false,
    });
  }
  return handle.idleId;
}
function sandboxCancelIdleCallback(id) {
  const handle = idleCallbackHandles.get(Number(id));
  if (!handle || handle.finished) return;
  handle.cancelled = true;
  idleCallbackHandles.delete(handle.idleId);
  virtualTimers.delete(handle.idleId);
  if (handle.timeoutId !== null) virtualTimers.delete(handle.timeoutId);
}
function installIdleCallbacks() {
  Object.defineProperty(SandboxIdleDeadline.prototype, Symbol.toStringTag, { value: 'IdleDeadline', configurable: true });
  define('requestIdleCallback', sandboxRequestIdleCallback);
  define('cancelIdleCallback', sandboxCancelIdleCallback);
  define('IdleDeadline', SandboxIdleDeadline);
}
installIdleCallbacks();
function earliestIdleDeadlineTaskTime() {
  let earliest = Infinity;
  for (const task of virtualTimers.values()) {
    if (task.kind === TASK_KIND_IDLE) continue;
    earliest = Math.min(earliest, task.time);
  }
  return earliest;
}

// Prioritized Task Scheduling. Scheduler tasks share the virtual task queue
// with timers and posted messages; effective priorities only choose between
// tasks that are runnable at the same virtual time. Delayed postTask calls are
// first timer tasks, as the specification requires, and enqueue their real
// scheduler task when that virtual timer fires.
const taskPriorities = new Set(['user-blocking', 'user-visible', 'background']);
function validateTaskPriority(value, label = 'priority') {
  const priority = String(value);
  if (!taskPriorities.has(priority)) throw new TypeError(`Invalid ${label}: ${priority}`);
  return priority;
}
function schedulerEffectivePriority(prioritySource, continuation) {
  const priority = typeof prioritySource === 'string'
    ? prioritySource
    : taskSignalStates.get(prioritySource)?.priority ?? 'user-visible';
  const base = priority === 'user-blocking'
    ? TASK_PRIORITY_USER_BLOCKING
    : priority === 'background'
      ? TASK_PRIORITY_BACKGROUND
      : TASK_PRIORITY_USER_VISIBLE;
  return base + (continuation ? 1 : 0);
}
const taskSignalStates = new WeakMap();
class SandboxTaskPriorityChangeEvent extends window.Event {
  constructor(type, init = {}) {
    if (init?.previousPriority === undefined) {
      throw new TypeError("Failed to construct 'TaskPriorityChangeEvent': previousPriority is required.");
    }
    const previousPriority = validateTaskPriority(init.previousPriority, 'previousPriority');
    super(type, init);
    Object.defineProperty(this, 'previousPriority', { value: previousPriority, enumerable: true });
  }
}
class SandboxTaskSignal extends window.AbortSignal {
  constructor() {
    super();
    throw new TypeError('Illegal constructor');
  }
  get priority() {
    const state = taskSignalStates.get(this);
    if (!state) throw new TypeError('Illegal invocation');
    return state.priority;
  }
  get onprioritychange() {
    return taskSignalStates.get(this)?.onprioritychange ?? null;
  }
  set onprioritychange(handler) {
    const state = taskSignalStates.get(this);
    if (!state) throw new TypeError('Illegal invocation');
    if (state.onprioritychange) this.removeEventListener('prioritychange', state.onprioritychange);
    state.onprioritychange = typeof handler === 'function' ? handler : null;
    if (state.onprioritychange) this.addEventListener('prioritychange', state.onprioritychange);
  }
  static any(signals, init = {}) {
    return createDependentTaskSignal(signals, init);
  }
}
function installTaskSignal(signal, priority) {
  Object.setPrototypeOf(signal, SandboxTaskSignal.prototype);
  taskSignalStates.set(signal, {
    priority,
    priorityChanging: false,
    onprioritychange: null,
    source: null,
    dependents: new Set(),
  });
}
function signalPriorityChange(signal, priority) {
  const state = taskSignalStates.get(signal);
  if (!state) throw new TypeError('Illegal invocation');
  if (state.priorityChanging) {
    throw new window.DOMException('The task signal priority is already changing.', 'NotAllowedError');
  }
  if (state.priority === priority) return;
  const previousPriority = state.priority;
  state.priorityChanging = true;
  try {
    state.priority = priority;
    signal.dispatchEvent(new SandboxTaskPriorityChangeEvent('prioritychange', { previousPriority }));
    for (const dependent of state.dependents) propagateTaskSignalPriority(dependent, priority);
  } finally {
    state.priorityChanging = false;
  }
}
function propagateTaskSignalPriority(signal, priority) {
  const state = taskSignalStates.get(signal);
  if (!state || state.priority === priority) return;
  const previousPriority = state.priority;
  state.priority = priority;
  for (const dependent of state.dependents) propagateTaskSignalPriority(dependent, priority);
  signal.dispatchEvent(new SandboxTaskPriorityChangeEvent('prioritychange', { previousPriority }));
}
function createDependentTaskSignal(signals, init = {}) {
  if (!signals || typeof signals[Symbol.iterator] !== 'function') {
    throw new TypeError("Failed to execute 'any' on 'TaskSignal': parameter 1 is not iterable.");
  }
  const controller = new window.AbortController();
  const result = controller.signal;
  const priorityInit = init?.priority ?? 'user-visible';
  let source = null;
  let initialPriority;
  if (typeof priorityInit === 'string') {
    initialPriority = validateTaskPriority(priorityInit);
  } else if (taskSignalStates.has(priorityInit)) {
    source = priorityInit;
    initialPriority = taskSignalStates.get(priorityInit).priority;
  } else {
    throw new TypeError("Failed to execute 'any' on 'TaskSignal': priority is neither a TaskPriority nor a TaskSignal.");
  }
  installTaskSignal(result, initialPriority);
  const resultState = taskSignalStates.get(result);
  resultState.source = source;
  if (source) taskSignalStates.get(source).dependents.add(result);
  for (const sourceSignal of signals) {
    if (!sourceSignal || typeof sourceSignal.addEventListener !== 'function') {
      throw new TypeError("Failed to execute 'any' on 'TaskSignal': parameter 1 contains a non-AbortSignal value.");
    }
    if (sourceSignal.aborted) controller.abort(sourceSignal.reason);
    else sourceSignal.addEventListener('abort', () => controller.abort(sourceSignal.reason), { once: true });
  }
  return result;
}
class SandboxTaskController extends window.AbortController {
  constructor(init = {}) {
    super();
    installTaskSignal(this.signal, validateTaskPriority(init?.priority ?? 'user-visible'));
  }
  setPriority(priority) {
    signalPriorityChange(this.signal, validateTaskPriority(priority));
  }
}

function validateSchedulerDelay(value) {
  if (value === undefined) return 0;
  const delay = Number(value);
  if (!Number.isInteger(delay) || delay < 0 || delay > Number.MAX_SAFE_INTEGER) {
    throw new TypeError("Failed to execute 'postTask' on 'Scheduler': delay is outside the supported range.");
  }
  return delay;
}
function validateSchedulerSignal(value) {
  if (value === undefined || value === null) return null;
  if (typeof value !== 'object' && typeof value !== 'function') {
    throw new TypeError("Failed to execute 'postTask' on 'Scheduler': signal is not an AbortSignal.");
  }
  if (typeof value.addEventListener !== 'function' || typeof value.removeEventListener !== 'function') {
    throw new TypeError("Failed to execute 'postTask' on 'Scheduler': signal is not an AbortSignal.");
  }
  return value;
}
function scheduleAbortableSchedulerTask({ signal, prioritySource, continuation, delay, run }) {
  let resolveTask;
  let rejectTask;
  const result = new window.Promise((resolve, reject) => {
    resolveTask = resolve;
    rejectTask = reject;
  });
  let taskId = null;
  let cancelled = false;
  let started = false;
  const abortTask = () => {
    if (cancelled || started) return;
    cancelled = true;
    if (taskId !== null) virtualTimers.delete(taskId);
    rejectTask(signal.reason);
  };
  if (signal) signal.addEventListener('abort', abortTask, { once: true });
  const enqueueRunnableTask = () => {
    if (cancelled || signal?.aborted) return;
    taskId = enqueueVirtualTask(() => {
      if (cancelled) return;
      started = true;
      if (signal) signal.removeEventListener('abort', abortTask);
      run(resolveTask, rejectTask);
    }, {
      kind: TASK_KIND_SCHEDULER,
      priority: () => schedulerEffectivePriority(prioritySource, continuation),
    });
  };
  if (delay > 0) {
    taskId = enqueueVirtualTask(enqueueRunnableTask, {
      kind: TASK_KIND_SCHEDULER_DELAY,
      delay,
      priority: TASK_PRIORITY_USER_VISIBLE,
    });
  } else {
    enqueueRunnableTask();
  }
  return result;
}
let runningSchedulerState = null;
function setRunningSchedulerState(schedulerState) {
  runningSchedulerState = schedulerState;
}
// Promise jobs carry scheduler continuation state in the specification. V8's
// promise-only hooks expose the jobs crossing this host boundary without exposing
// any host task source to sandboxed code. The hook is installed lazily: pages that
// never use these scheduling APIs pay no instrumentation cost. The WeakMap does
// not retain promise objects after the page releases them.
const promiseSchedulerStates = new WeakMap();
const schedulerStateAsyncFrames = [];
let schedulerContinuationHook = null;
function ensureSchedulerContinuationTracking() {
  if (schedulerContinuationHook) return;
  schedulerContinuationHook = promiseHooks.createHook({
    init(promise) {
      if (runningSchedulerState) promiseSchedulerStates.set(promise, runningSchedulerState);
    },
    before(promise) {
      const state = promiseSchedulerStates.get(promise);
      if (!state) return;
      schedulerStateAsyncFrames.push({ promise, previous: runningSchedulerState });
      runningSchedulerState = state;
    },
    after(promise) {
      for (let index = schedulerStateAsyncFrames.length - 1; index >= 0; index -= 1) {
        if (schedulerStateAsyncFrames[index].promise !== promise) continue;
        const [frame] = schedulerStateAsyncFrames.splice(index, 1);
        runningSchedulerState = frame.previous;
        break;
      }
    },
  });
}
function sandboxPostTask(callback, options = {}) {
  ensureSchedulerContinuationTracking();
  if (typeof callback !== 'function') {
    throw new TypeError("Failed to execute 'postTask' on 'Scheduler': parameter 1 is not of type 'Function'.");
  }
  const signal = validateSchedulerSignal(options?.signal);
  const delay = validateSchedulerDelay(options?.delay);
  const explicitPriority = options?.priority === undefined ? null : validateTaskPriority(options.priority);
  const prioritySource = explicitPriority ?? (signal && taskSignalStates.has(signal) ? signal : 'user-visible');
  if (signal?.aborted) return window.Promise.reject(signal.reason);
  return scheduleAbortableSchedulerTask({
    signal,
    prioritySource,
    continuation: false,
    delay,
    run(resolveTask, rejectTask) {
      const schedulerState = { abortSource: signal, prioritySource };
      const previousSchedulerState = runningSchedulerState;
      runningSchedulerState = schedulerState;
      try {
        resolveTask(callback());
      } catch (error) {
        rejectTask(error);
      } finally {
        runningSchedulerState = previousSchedulerState;
      }
    },
  });
}
function sandboxSchedulerYield() {
  ensureSchedulerContinuationTracking();
  const inheritedState = runningSchedulerState;
  const signal = inheritedState?.abortSource ?? null;
  const prioritySource = inheritedState?.prioritySource ?? 'user-visible';
  if (signal?.aborted) return window.Promise.reject(signal.reason);
  return scheduleAbortableSchedulerTask({
    signal,
    prioritySource,
    continuation: true,
    delay: 0,
    run(resolveTask) {
      resolveTask(undefined);
    },
  });
}
const schedulerConstructionToken = Symbol('sandbox-scheduler');
class SandboxScheduler {
  constructor(token) {
    if (token !== schedulerConstructionToken) throw new TypeError('Illegal constructor');
  }
  postTask(callback, options = {}) {
    return sandboxPostTask(callback, options);
  }
  yield() {
    return sandboxSchedulerYield();
  }
}
function installScheduler() {
  Object.defineProperty(SandboxScheduler.prototype, Symbol.toStringTag, { value: 'Scheduler', configurable: true });
  define('Scheduler', SandboxScheduler);
  define('scheduler', new SandboxScheduler(schedulerConstructionToken));
  define('TaskController', SandboxTaskController);
  define('TaskSignal', SandboxTaskSignal);
  define('TaskPriorityChangeEvent', SandboxTaskPriorityChangeEvent);
}
installScheduler();

// Animation libraries rightly use `performance.now()` as their clock. Expose
// the same virtual clock that schedules their frames; otherwise a fast
// deterministic execution samples wall-clock-dependent transition intermediates.
// Also implement the standard Performance Timeline / Navigation Timing / User
// Timing methods that jsdom omits so browser code querying navigation entries
// or recording marks works deterministically.
const deterministicPerformance = Object.create(window.performance ?? null);
function performanceEntryToJSON() {
  const out = {};
  for (const [key, value] of Object.entries(this)) {
    if (typeof value !== 'function') out[key] = value;
  }
  return out;
}
const navigationEntry = {
  name: window.location?.href ?? baseUrl,
  entryType: 'navigation',
  startTime: 0,
  duration: 0,
  initiatorType: 'navigation',
  nextHopProtocol: '',
  workerStart: 0,
  redirectStart: 0,
  redirectEnd: 0,
  fetchStart: 0,
  domainLookupStart: 0,
  domainLookupEnd: 0,
  connectStart: 0,
  secureConnectionStart: 0,
  connectEnd: 0,
  requestStart: 0,
  responseStart: 0,
  responseEnd: 0,
  transferSize: 0,
  encodedBodySize: 0,
  decodedBodySize: 0,
  unloadEventStart: 0,
  unloadEventEnd: 0,
  domInteractive: 0,
  domContentLoadedEventStart: 0,
  domContentLoadedEventEnd: 0,
  domComplete: 0,
  loadEventStart: 0,
  loadEventEnd: 0,
  type: 'navigate',
  redirectCount: 0,
  toJSON: performanceEntryToJSON,
};
const performanceEntries = [navigationEntry];
function resolvePerformanceMarkTime(markOrTime, fallback) {
  if (typeof markOrTime === 'number' && Number.isFinite(markOrTime)) return markOrTime;
  if (typeof markOrTime === 'string') {
    for (let index = performanceEntries.length - 1; index >= 0; index -= 1) {
      const entry = performanceEntries[index];
      if (entry.entryType === 'mark' && entry.name === markOrTime) return entry.startTime;
    }
    if (Object.prototype.hasOwnProperty.call(navigationEntry, markOrTime) && typeof navigationEntry[markOrTime] === 'number') {
      return navigationEntry[markOrTime];
    }
  }
  return fallback;
}
function installPerformance() {
  Object.defineProperty(deterministicPerformance, 'now', { value: () => virtualNow, configurable: true });
  if (window.performance?.timeOrigin !== undefined) {
    Object.defineProperty(deterministicPerformance, 'timeOrigin', { value: state.virtualClock === true ? fixedNow : window.performance.timeOrigin, configurable: true });
  }
  Object.defineProperty(deterministicPerformance, 'getEntries', {
    configurable: true,
    value: () => [...performanceEntries],
  });
  Object.defineProperty(deterministicPerformance, 'getEntriesByType', {
    configurable: true,
    value: (type) => performanceEntries.filter((entry) => entry.entryType === String(type)),
  });
  Object.defineProperty(deterministicPerformance, 'getEntriesByName', {
    configurable: true,
    value: (name, type) => performanceEntries.filter(
      (entry) => entry.name === String(name) && (type === undefined || entry.entryType === String(type)),
    ),
  });
  Object.defineProperty(deterministicPerformance, 'mark', {
    configurable: true,
    value: (name, options = {}) => {
      const startTime = typeof options?.startTime === 'number' && Number.isFinite(options.startTime)
        ? options.startTime
        : virtualNow;
      const entry = {
        name: String(name),
        entryType: 'mark',
        startTime,
        duration: 0,
        detail: options?.detail ?? null,
        toJSON: performanceEntryToJSON,
      };
      performanceEntries.push(entry);
      return entry;
    },
  });
  Object.defineProperty(deterministicPerformance, 'measure', {
    configurable: true,
    value: (name, startOrOptions, endMark) => {
      let startTime = 0;
      let endTime = virtualNow;
      let detail = null;
      if (startOrOptions && typeof startOrOptions === 'object') {
        detail = startOrOptions.detail ?? null;
        const hasStart = startOrOptions.start !== undefined;
        const hasEnd = startOrOptions.end !== undefined;
        const hasDuration = typeof startOrOptions.duration === 'number' && Number.isFinite(startOrOptions.duration);
        if (hasStart) startTime = resolvePerformanceMarkTime(startOrOptions.start, 0);
        if (hasEnd) endTime = resolvePerformanceMarkTime(startOrOptions.end, virtualNow);
        if (hasDuration && hasStart && !hasEnd) endTime = startTime + startOrOptions.duration;
        else if (hasDuration && hasEnd && !hasStart) startTime = endTime - startOrOptions.duration;
      } else {
        if (startOrOptions !== undefined) startTime = resolvePerformanceMarkTime(startOrOptions, 0);
        if (endMark !== undefined) endTime = resolvePerformanceMarkTime(endMark, virtualNow);
      }
      const entry = {
        name: String(name),
        entryType: 'measure',
        startTime,
        duration: endTime - startTime,
        detail,
        toJSON: performanceEntryToJSON,
      };
      performanceEntries.push(entry);
      return entry;
    },
  });
  Object.defineProperty(deterministicPerformance, 'clearMarks', {
    configurable: true,
    value: (name) => {
      for (let index = performanceEntries.length - 1; index >= 0; index -= 1) {
        const entry = performanceEntries[index];
        if (entry.entryType === 'mark' && (name === undefined || entry.name === String(name))) {
          performanceEntries.splice(index, 1);
        }
      }
    },
  });
  Object.defineProperty(deterministicPerformance, 'clearMeasures', {
    configurable: true,
    value: (name) => {
      for (let index = performanceEntries.length - 1; index >= 0; index -= 1) {
        const entry = performanceEntries[index];
        if (entry.entryType === 'measure' && (name === undefined || entry.name === String(name))) {
          performanceEntries.splice(index, 1);
        }
      }
    },
  });
  Object.defineProperty(deterministicPerformance, 'clearResourceTimings', {
    configurable: true,
    value: () => {
      for (let index = performanceEntries.length - 1; index >= 0; index -= 1) {
        if (performanceEntries[index].entryType === 'resource') performanceEntries.splice(index, 1);
      }
    },
  });
  Object.defineProperty(deterministicPerformance, 'setResourceTimingBufferSize', {
    configurable: true,
    value: () => {},
  });
  define('performance', deterministicPerformance);
}
installPerformance();
// Time-dependent DOM state: elements that a callback pending at settle (see
// SETTLE_QUIET_MS) mutates or inserts (with the inserted subtrees) are recorded, so their values
// are reported as time-dependent instead of as a fact about the screen. Every timer or
// animation-frame mutation is also recorded: when the document never goes quiet, the executor
// cannot prove that such a value is independent of the drain bound.
const timeMutatedElements = new WeakSet();
const timeInsertedNodes = new WeakSet();
const timerMutatedElements = new WeakSet();
const timerInsertedNodes = new WeakSet();
function attributeMutationRecord(record, mutated, inserted) {
  if (record.type === 'childList') {
    for (const added of record.addedNodes) {
      if (added.nodeType === 1) inserted.add(added);
      else if (added.parentElement) mutated.add(added.parentElement);
    }
    for (const removed of record.removedNodes) {
      if (removed.nodeType !== 1 && record.target.nodeType === 1) mutated.add(record.target);
    }
  } else if (record.type === 'characterData') {
    if (record.target.parentElement) mutated.add(record.target.parentElement);
  } else if (record.target.nodeType === 1) {
    mutated.add(record.target);
  }
}
function attributeTimeMutations(records) {
  if (records.length) noteStyleInputChange();
  if (runningTimerCallback === null) return;
  for (const record of records) {
    attributeMutationRecord(record, timerMutatedElements, timerInsertedNodes);
    if (runningTimeDependentCallback) attributeMutationRecord(record, timeMutatedElements, timeInsertedNodes);
  }
}
// Observed only while a timer callback and its microtask run, so boot work pays nothing.
let timeObserver;
function installTimeObserver() {
  timeObserver = new window.MutationObserver(attributeTimeMutations);
}
installTimeObserver();
const timeObserverOptions = { childList: true, subtree: true, attributes: true, characterData: true };
async function drainVirtualTimers(maxRecurringCallbacks = 512, maxCallbacks = 8192) {
  let fired = 0;
  let recurringFired = 0;
  // Recurring work (intervals, animation-frame loops, timers that reschedule their
  // own callback) can keep the virtual event loop nonempty forever, so it has a
  // tight bound. Finite one-shot work must be allowed to finish before the
  // document can settle; only a much larger backstop bounds one-shot chains that
  // never end. Reaching a bound only stops the pass: each step still runs the
  // earliest due timer, so work is never reordered, and the timers left over are
  // reported as `remaining`.
  // The first virtual callback is a new task too: application work already queued
  // by the preceding task finishes its microtask checkpoint before it is chosen.
  await hostTaskBoundary();
  while (virtualTimers.size && recurringFired < maxRecurringCallbacks && fired < maxCallbacks) {
    const chosen = chooseVirtualTask();
    if (!chosen) break;
    // Leave the earliest unbounded continuation pending across passes.
    // Skipping it would execute later tasks out of order.
    if (chosen.timer.distantTimerDepth >= MAX_DISTANT_TIMER_DEPTH) {
      markTimeStateBeyondHorizon();
      break;
    }
    virtualTimers.delete(chosen.id);
    if (settleTime === null && chosen.timer.time - lastMutationTime >= SETTLE_QUIET_MS) {
      settleAfterQuiet();
      await captureRequestedTimeSnapshot('settle', settleTime);
    }
    advanceVirtualTime(chosen.timer.time);
    if (chosen.timer.repeat) {
      // The active firing and any zero-delay continuations still own the
      // current deadline. clearInterval inside the callback cancels this copy.
      const time = virtualNow + chosen.timer.interval;
      virtualTimers.set(chosen.id, { ...chosen.timer, time, stateTime: time });
    }
    fired += 1;
    if (chosen.timer.recurring) recurringFired += 1;
    beginVirtualTask(chosen.timer);
    timeObserver.observe(window.document, timeObserverOptions);
    try {
      const args = chosen.timer.animationFrame ? [virtualNow] : chosen.timer.args;
      chosen.timer.callback(...args);
    } catch (error) {
      errors.push(serializeError(error, { type: 'timer-error' }));
    }
    await hostTaskBoundary();
    attributeTimeMutations(timeObserver.takeRecords());
    timeObserver.disconnect();
    if (!chosen.timer.scrollFrame && !chosen.timer.sweepInduced && settleTime !== null && runningCallbackStateTime > settleTime) {
      notePostSettleTime(runningCallbackStateTime);
      await captureRequestedTimeSnapshot('time', runningCallbackStateTime);
    }
    endVirtualTask();
  }
  if (virtualTimers.size === 0 && settleTime === null) {
    settleAfterQuiet();
    await captureRequestedTimeSnapshot('settle', settleTime);
  }
  return { fired, recurringFired, remaining: virtualTimers.size, virtualNow };
}

// `relList.supports()` is feature detection, and applications branch on it. jsdom
// supports only `stylesheet` on link and throws for a and area, so code took fallback
// paths the reference engine never takes (a prefetch `fetch` instead of a prefetch link,
// a modulepreload polyfill). The HTML Standard leaves a link's supported tokens to the
// user agent, so these are the reference engine's answers, measured in Chrome 158
// headless (#1488). Other token lists keep jsdom's own validation.
const REFERENCE_REL_TOKENS = new Map([
  ['link', new Set(['alternate', 'apple-touch-icon', 'apple-touch-icon-precomposed', 'canonical',
    'compression-dictionary', 'dns-prefetch', 'icon', 'manifest', 'modulepreload', 'next',
    'preconnect', 'prefetch', 'preload', 'prerender', 'stylesheet'])],
  ['a', new Set(['noopener', 'noreferrer', 'opener'])],
  ['area', new Set(['noopener', 'noreferrer', 'opener'])],
]);
function installReferenceRelTokens() {
  {
    const tokenListImpl = Object.getPrototypeOf(idlUtils.implForWrapper(window.document.createElement('link').relList));
    const validationSteps = tokenListImpl._validationSteps;
    tokenListImpl._validationSteps = function (token) {
      const owner = this._element;
      const tokens = this._attributeLocalName === 'rel' && owner?._namespaceURI === 'http://www.w3.org/1999/xhtml'
        ? REFERENCE_REL_TOKENS.get(owner._localName) : undefined;
      if (!tokens) return validationSteps.call(this, token);
      return tokens.has(token.replace(/[A-Z]/g, (letter) => letter.toLowerCase()));
    };
  }
}
installReferenceRelTokens();
// Preload and prefetch links that name a file in the served build load from it. The
// load event is asynchronous, as in a browser, so listeners attached immediately after
// append still observe it. Any other target fires neither event and stays pending in the
// network ledger with its reason: its outcome depends on a server dui does not run.
// Stylesheet links are not handled here: jsdom fetches them through
// `localResourceInterceptor` and fires `load` or `error` from that fetch's outcome.
function installLinkResources() {
  const resourceObserver = new window.MutationObserver((records) => {
    for (const record of records) {
      for (const node of record.addedNodes) {
        if (node?.nodeType !== 1 || node.localName !== "link") continue;
        const rel = (node.getAttribute("rel") ?? "").replace(/[A-Z]/g, (letter) => letter.toLowerCase())
          .split(/[\t\n\f\r ]+/).filter(Boolean);
        if (rel.includes("stylesheet")) continue;
        const kind = ["modulepreload", "preload", "prefetch"].find((token) => rel.includes(token));
        if (!kind) continue;
        const href = node.getAttribute("href");
        if (!href) continue;
        const file = resolveLocal(href);
        let isFile = false;
        try { isFile = Boolean(file) && statSync(file).isFile(); } catch { isFile = false; }
        let url = href;
        try { url = new URL(href, window.document.baseURI).href; } catch { url = href; }
        if (isFile) {
          network.answered.push({ url, type: kind, source: "local-file", file });
          setTimeout(() => node.dispatchEvent(new window.Event("load")), 0);
          continue;
        }
        network.pending.push({
          url,
          type: kind,
          source: "unavailable",
          reason: crossOriginUrl(url)
            ? "no recorded remote response"
            : "no file in the served build answers this path",
        });
      }
    }
  });
  resourceObserver.observe(window.document, { childList: true, subtree: true });
}
installLinkResources();

// jsdom does not implement the SVG anchor subclass used by framework runtime checks.
// Elements still come from jsdom; this only supplies the missing standard interface identity.
function installPlatformGlobals() {
  if (typeof window.SVGAElement === 'undefined' && typeof window.SVGElement === 'function') {
    define('SVGAElement', class SVGAElement extends window.SVGElement {});
  }
  // Standard web platform objects present in Node but absent from jsdom's window.
  for (const name of [
    "ByteLengthQueuingStrategy",
    "CountQueuingStrategy",
    "ReadableStream",
    "WritableStream",
    "TransformStream",
    "CompressionStream",
    "DecompressionStream",
    "TextEncoder",
    "TextDecoder",
    "structuredClone",
    "queueMicrotask",
    "AbortController",
    "AbortSignal",
    "EventTarget",
    "performance",
  ]) {
    if (typeof window[name] === "undefined" && typeof globalThis[name] !== "undefined") define(name, globalThis[name]);
  }
}
installPlatformGlobals();
function bridgeAbortSignal(signal) {
  const controller = new globalThis.AbortController();
  if (signal.aborted) {
    controller.abort(signal.reason);
  } else {
    signal.addEventListener('abort', () => controller.abort(signal.reason), { once: true });
  }
  return controller.signal;
}
function sandboxRequestConstructor() {
  const NativeRequest = globalThis.Request;
  const SandboxRequest = new Proxy(NativeRequest, {
    construct(target, args, newTarget) {
      if (args.length === 0) {
        return Reflect.construct(target, args, newTarget === SandboxRequest ? target : newTarget);
      }
      const [input, init] = args;
      let resolvedInput = input;
      if (typeof input === 'string' || (window.URL && input instanceof window.URL) || input instanceof URL) {
        try {
          resolvedInput = new URL(String(input), window.location.href).href;
        } catch {
          resolvedInput = input;
        }
      }
      let resolvedInit = init;
      if (
        init
        && typeof init === 'object'
        && window.AbortSignal
        && init.signal instanceof window.AbortSignal
        && !(init.signal instanceof globalThis.AbortSignal)
      ) {
        resolvedInit = { ...init, signal: bridgeAbortSignal(init.signal) };
      }
      const nextArgs = args.length >= 2 ? [resolvedInput, resolvedInit] : [resolvedInput];
      return Reflect.construct(target, nextArgs, newTarget === SandboxRequest ? target : newTarget);
    },
  });
  return SandboxRequest;
}
function installRequestGlobals() {
  if (typeof globalThis.Headers !== "undefined") define("Headers", globalThis.Headers);
  if (typeof globalThis.Response !== "undefined") define("Response", globalThis.Response);
  if (typeof globalThis.Request !== "undefined") define("Request", sandboxRequestConstructor());
}
installRequestGlobals();
const preferredColorScheme = state.media?.['prefers-color-scheme'] === 'dark' ? 'dark' : 'light';
// Browser APIs jsdom deliberately does not implement. These are stubs, not answers:
// observers never fire unless application code explicitly invokes its own callback.
function installViewportGlobals() {
  define('innerWidth', width);
  define('innerHeight', height);
  // The render-web verification profile emulates one screen of the requested
  // dimensions. jsdom's zero-size Screen would disagree with the CSS cascade.
  Object.defineProperties(window.screen, {
    width: { value: width, configurable: true },
    height: { value: height, configurable: true },
  });
  if (!window.matchMedia) {
    // Standalone probes use the same baseline as MediaEnvironment::default.
    const selectedMedia = {
      'prefers-color-scheme': preferredColorScheme,
      'forced-colors': state.media?.['forced-colors'] ?? 'none',
      'prefers-contrast': state.media?.['prefers-contrast'] ?? 'no-preference',
      hover: state.media?.hover ?? 'hover',
      pointer: state.media?.pointer ?? 'fine',
      'prefers-reduced-motion': state.media?.['prefers-reduced-motion'] ?? 'no-preference',
    };
    function mediaArmMatches(arm) {
      const negate = /^not\s+/.test(arm);
      const q = arm.replace(/^(?:only|not)\s+/, '');
      let matches = !/^print(?:\s|$)/.test(q);
      for (const [, bound, axis, raw] of q.matchAll(/\(\s*(?:(min|max)-)?(?:device-)?(width|height)\s*:\s*(\d*\.?\d+)px\s*\)/g)) {
        const actual = axis === 'width' ? width : height;
        const px = Number(raw);
        matches &&= bound === 'min' ? actual >= px : bound === 'max' ? actual <= px : actual === px;
      }
      for (const [, feature, expected] of q.matchAll(/\(\s*(hover|pointer|prefers-reduced-motion|prefers-color-scheme|prefers-contrast|forced-colors)\s*(?::\s*([^()]*?))?\s*\)/g)) {
        const selected = selectedMedia[feature];
        matches &&= expected === undefined
          ? selected !== 'none' && selected !== 'no-preference'
          : selected === expected;
      }
      return negate ? !matches : matches;
    }
    define('matchMedia', (query) => {
      const matches = String(query).toLowerCase().split(',').some((arm) => mediaArmMatches(arm.trim()));
      return {
        media: query, matches, onchange: null,
        addEventListener() {}, removeEventListener() {},
        addListener() {}, removeListener() {}, dispatchEvent() { return false; },
      };
    });
  }
}
installViewportGlobals();
// Drive script effects on the existing virtual clock.
// Keyframes never write inline styles. The missing interpolation can affect
// application reads, so even completed effects mark this execution unverified.
const activeEffects = new Map();
let scriptAnimationCount = 0;
const effectTask = 'script-animation';
const effectToken = Symbol();
// Every effect that was not cancelled, as data for the sampler, with its target.
const recordedEffects = new Map();
const scriptEffects = () => [...recordedEffects.values()].map(({ effect }) => effect);
// The effects of one element, for the tree that names their target.
function scriptEffectNames(node) {
  if (!recordedEffects.size || capturingReadTime) return undefined;
  const own = [...recordedEffects.values()].filter(({ target }) => target === node);
  return own.length ? own.map(({ effect }) => effect.name) : undefined;
}
const maxScriptAnimations = 512;
class ScriptAnimation extends window.EventTarget {
  #task;
  #state = 'running';
  #completion;
  #start = virtualNow;
  #end;
  #retain;
  constructor(token, target, duration, id, retain, effect) {
    super();
    if (token !== effectToken) throw new window.TypeError('Illegal constructor');
    this.id = id;
    this.onfinish = null;
    this.oncancel = null;
    this.#end = duration;
    this.#retain = retain;
    activeEffects.set(this, target);
    // An effect without keyframes runs, but changes nothing.
    if (effect.rule) recordedEffects.set(this, { target, effect: { ...effect, startMs: virtualNow } });
    // An endless effect never finishes, so nothing waits for it.
    if (Number.isFinite(duration)) this.#task = enqueueVirtualTask(() => this.#complete(false), { delay: duration, kind: effectTask });
  }
  get playState() { return this.#state; }
  get playbackRate() { return 1; }
  get currentTime() {
    if (this.#state === 'idle') return null;
    return this.#state === 'finished' ? this.#end : virtualNow - this.#start;
  }
  get finished() {
    if (!this.#completion) {
      this.#completion = window.Promise.withResolvers();
      if (this.#state === 'finished') this.#completion.resolve(this);
    }
    return this.#completion.promise;
  }
  #complete(cancelled) {
    if (this.#task !== undefined) cancelVirtualTask(this.#task, [effectTask]);
    if (cancelled) recordedEffects.delete(this);
    if (cancelled || !this.#retain) activeEffects.delete(this);
    this.#state = cancelled ? 'idle' : 'finished';
    if (cancelled) {
      this.#completion?.reject(new window.DOMException('Animation cancelled', 'AbortError'));
      this.#completion = undefined;
    } else {
      this.#completion?.resolve(this);
    }
    const type = cancelled ? 'cancel' : 'finish';
    enqueueVirtualTask(() => {
      const event = new window.Event(type);
      this.dispatchEvent(event);
      if (typeof this['on' + type] === 'function') this['on' + type](event);
    }, { kind: effectTask });
  }
  finish() {
    if (this.#end === Infinity) throw new window.DOMException('An endless effect has no end', 'InvalidStateError');
    if (this.#state === 'finished') return;
    // The time jumps to the end, so from now on the effect is that of an earlier start.
    const recorded = recordedEffects.get(this);
    if (recorded) recorded.effect.startMs = virtualNow - this.#end;
    this.#complete(false);
  }
  cancel() {
    if (this.#state !== 'idle') this.#complete(true);
  }
}
function installScriptAnimations() {
  Object.defineProperty(window.Element.prototype, 'animate', {
    configurable: true, writable: true,
    value: function animate(keyframes, options = {}) {
      if (!(this instanceof window.Element)) throw new window.TypeError('Illegal invocation');
      const timing = typeof options === 'number' ? { duration: options } : options ?? {};
      const duration = timing.duration === 'auto' ? 0 : Number(timing.duration ?? 0);
      const iterations = Number(timing.iterations ?? 1);
      const end = Math.max(0, Number(timing.delay ?? 0) + duration * iterations + Number(timing.endDelay ?? 0));
      if (!Number.isFinite(duration) || duration < 0 || Number.isNaN(iterations) || iterations < 0) {
        throw new window.TypeError('Invalid animation duration or iteration count');
      }
      const fill = timing.fill ?? 'auto';
      if ((end !== Infinity && !(end <= TIME_STATE_HORIZON_MS)) ||
          !['none', 'auto', 'forwards', 'backwards', 'both'].includes(fill) || timing.timeline !== undefined ||
          timing.pseudoElement != null || scriptAnimationCount >= maxScriptAnimations) {
        throw new window.DOMException('Unsupported script animation timing or budget', 'NotSupportedError');
      }
      const fail = (message) => { throw new window.TypeError(message); };
      const name = `dui-script-${scriptAnimationCount}`;
      const frames = keyframesOf(keyframes, fail);
      const effect = { name, ...timingOf(timing, fail), rule: frames.length ? keyframesRule(name, frames) : undefined };
      scriptAnimationCount++;
      return new ScriptAnimation(effectToken, this, end, String(timing.id ?? ''), fill === 'both' || fill === 'forwards', effect);
    },
  });
  for (const prototype of [window.Element.prototype, window.Document.prototype]) {
    Object.defineProperty(prototype, 'getAnimations', {
      configurable: true, writable: true,
      value: function getAnimations(options) {
        const result = [];
        for (const [animation, target] of activeEffects) {
          if (target === this || ((this.nodeType === 9 || options?.subtree) && this.contains(target))) {
            result.push(animation);
          }
        }
        return result;
      },
    });
  }
}
installScriptAnimations();
const layoutMeasurements = (() => {
  if (!measurementsPath) return { round: 0, boxes: {}, lookups: [] };
  try {
    const value = JSON.parse(readFileSync(measurementsPath, 'utf8'));
    return {
      round: Number.isFinite(value.round) ? value.round : 0,
      boxes: value.boxes && typeof value.boxes === 'object' ? value.boxes : {},
      lookups: Array.isArray(value.lookups) ? value.lookups : [],
      readTime: value.readTime,
      rectanglePaths: value.rectanglePaths,
      compactFeedback: value.compactFeedback === true,
      followRectangleReads: value.followRectangleReads === true,
      movedMetrics: value.movedMetrics,
      movedIntersections: value.movedIntersections,
      probeTexts: value.probeTexts,
      probePaths: value.probePaths,
    };
  } catch {
    return { round: 0, boxes: {}, lookups: [] };
  }
})();
const viewportScroll = { x: 0, y: 0 };
const MAX_READ_SAMPLES = 1024;
const measurementReads = [];
let measurementReadCount = 0;
// Preserve the complete per-axis counts even when the read sample fills.
const viewportScrollReads = { width: 0, height: 0, unknownWidth: 0, unknownHeight: 0 };
let measurementReadsTruncated = 0;
function countMeasurementRead() {
  measurementReadCount += 1;
}
const unresolvedMeasurementElements = new WeakMap();
// Layout taint (#922). A read answered with a non-finite value (NaN) hands application code
// a number Chrome never returns. Every comparison with it is false, so the code silently takes
// one branch, and from then on anything it commits, or declines to commit, may differ from
// Chrome. The value can be stored and used later, by any code, on any node, and it can also
// make the code *skip* a mutation, so no narrower observed scope (same task, later mutations,
// inserted subtree) bounds what it influenced. Once such an answer was handed out before
// settle, the whole settled screen is therefore unverified (layout-read-unknown). Reads that withhold an event
// instead of answering (an IntersectionObserver entry that is never delivered, an unloaded
// lazy image) hand out no fabricated value; the settled tree is the state before that event
// and keeps its existing handling.
let lastNonFiniteRead = null;
let pendingResizes = 0;
function notePendingResize() {
  pendingResizes++;
}
let deliverySnapshot;
const nonFiniteLayoutAnswers = { count: 0, apis: {}, first: null };
function noteNonFiniteLayoutAnswer(element, api) {
  lastNonFiniteRead = measurementReadCount;
  nonFiniteLayoutAnswers.count += 1;
  nonFiniteLayoutAnswers.apis[api] = (nonFiniteLayoutAnswers.apis[api] ?? 0) + 1;
  if (!nonFiniteLayoutAnswers.first) {
    let readXpath = null;
    try { readXpath = element?.nodeType === 1 ? xpath(element) : null; } catch { readXpath = null; }
    nonFiniteLayoutAnswers.first = { api, xpath: readXpath, readIndex: measurementReadCount };
  }
}
function finiteMeasurement(box) {
  return box && ['x', 'y', 'width', 'height'].every((key) => Number.isFinite(box[key]));
}
// Layout boxes come from dui-layout over the settled document and are keyed by settled
// XPath. A read can happen while the DOM still has nodes that are gone at settle, so the
// read-time XPath of the same node can differ from (or collide with) a settled XPath.
// Execution is deterministic, so the previous round reports, for each box lookup in order,
// the node's read-time and settled XPath. While this round's lookups repeat that prefix
// exactly, a lookup is the same node and is answered with its settled box (or unknown when
// the node did not survive to settle). An extra rectangle read of an already measured
// object in the same unchanged document can reuse its answer without consuming the
// next prior lookup. All other divergences end alignment.
const MAX_BOX_LOOKUPS = 4096;
const boxLookups = [];
let boxLookupCount = 0;
let boxLookupsAligned = true;
let priorLookupIndex = 0;
function takeLookupIndex() {
  const index = boxLookupCount;
  boxLookupCount += 1;
  return index;
}
function advancePriorLookup() {
  priorLookupIndex++;
}
function endLookupAlignment() {
  boxLookupsAligned = false;
}
// A displaced or detached target makes the raw read-time path unsafe after
// divergence. It can now belong to a different, fully measured sibling.
const unsafeFallbackPaths = new Set(layoutMeasurements.lookups
  .filter(row => row && row.xpath !== row.settledXpath)
  .map(row => row.xpath));
const measuredRectPaths = new Set();
let repeatedRects = new WeakMap();
let pendingRepeat;
let rectObserver;
function invalidateRepeatedRects() {
  repeatedRects = new WeakMap();
}
function currentRepeat(row) {
  return row && row.revision === scrollStyleRevision && row.url === window.location.href &&
    !hasElementScroll && !viewportScroll.x && !viewportScroll.y;
}
// CSSOM View gives an ordinary disconnected HTML element no associated box.
// Check the live node before requesting any geometry. A later insertion must
// never change this answer. Keep a cursor entry to detect changed read order.
const nodeConnected = Object.getOwnPropertyDescriptor(window.Node.prototype, 'isConnected').get;
const nodeDocument = Object.getOwnPropertyDescriptor(window.Node.prototype, 'ownerDocument').get;
// Snapshot the boundary together with the light tree. Never serialize closed
// contents or expose shadow-local text, form state, selectors or CSS as document
// data. Prove the light tree at this instant, including any empty,
// out-of-flow announcement region, without manufacturing source nodes.
const shadowMode = Object.getOwnPropertyDescriptor(window.ShadowRoot.prototype, 'mode').get;
const shadowAdopted = Object.getOwnPropertyDescriptor(window.ShadowRoot.prototype, 'adoptedStyleSheets').get;
const slotAssignment = window.HTMLSlotElement.prototype.assignedNodes;
const shadowFirst = Object.getOwnPropertyDescriptor(window.Node.prototype, 'firstChild').get;
const shadowNext = Object.getOwnPropertyDescriptor(window.Node.prototype, 'nextSibling').get;
const shadowAttrs = Object.getOwnPropertyDescriptor(window.Element.prototype, 'attributes').get;
const shadowStyle = Object.getOwnPropertyDescriptor(window.HTMLElement.prototype, 'style').get;
const shadowTag = Object.getOwnPropertyDescriptor(window.Element.prototype, 'localName').get;
const shadowAttribute = window.Element.prototype.getAttribute;
// A visually clipped region can still carry accessibility content. Require
// an empty live region, no light children and no other style or scroll source.
// Keep only enumerated facts, never the internal id or announcement text.
function emptyLiveRegion(host, child) {
  if (shadowFirst.call(host) || !(child instanceof window.HTMLElement) ||
      !['div', 'span'].includes(shadowTag.call(child)) || shadowFirst.call(child)) return;
  const attrs = shadowAttrs.call(child);
  if (attrs.length > 4 || Array.from(attrs).some(a => !['style', 'role', 'aria-live', 'id'].includes(a.name))) return;
  const live = shadowAttribute.call(child, 'aria-live');
  const role = shadowAttribute.call(child, 'role');
  if (!['polite', 'assertive'].includes(live) || !['status', 'alert'].includes(role)) return;
  const style = shadowStyle.call(child);
  if (style.length > 48 || style.position !== 'absolute' ||
      !/^rect\(0(?:px)?(?:,?\s+0(?:px)?){3}\)$/.test(style.clip) ||
      style.overflowX !== 'hidden' || style.overflowY !== 'hidden' ||
      !['0px', '1px'].includes(style.width) || !['0px', '1px'].includes(style.height)) return;
  for (const side of ['Top', 'Right', 'Bottom', 'Left']) {
    if (style['padding' + side] !== '0px' || style['border' + side + 'Width'] !== '0px' ||
        style['margin' + side] !== (style[side === 'Top' || side === 'Bottom' ? 'height' : 'width'] === '1px' ? '-1px' : '0px')) return;
  }
  for (const name of style) {
    if (!/^(?:position|height|width|clip|overflow-[xy]|overflow-wrap|white-space-collapse|white-space-trim|text-wrap-mode|(?:padding|margin)-(?:top|right|bottom|left)|border-(?:top|right|bottom|left)-(?:width|style|color)|border-image-(?:source|slice|width|outset|repeat))$/.test(name)) return;
  }
  if (style.borderImageSource !== 'none') return;
  return { live, role, empty: true, absolute: true, zeroClip: true, contained: true };
}
const MAX_SHADOW_NODES_PER_ROOT = 2048;
const MAX_SHADOW_NODES_PER_DOCUMENT = 16384;
const MAX_SHADOW_LIGHT_CHILDREN = 16384;
const MAX_SHADOW_TEXT_CHARS = 65536;
const MAX_SHADOW_SHEETS = 64;
const MAX_SHADOW_SHEET_CHARS = 1024 * 1024;
const MAX_SHADOW_SHEET_TOTAL_CHARS = 4 * 1024 * 1024;
let shadowNodeBudget = MAX_SHADOW_NODES_PER_DOCUMENT;
function resetShadowNodeBudget() {
  shadowNodeBudget = MAX_SHADOW_NODES_PER_DOCUMENT;
}

function shadowSlotMode(root) {
  return typeof root.slotAssignment === 'string' ? root.slotAssignment : 'named';
}
function shadowOmission(base, cause, reason) {
  return {
    ...base,
    projection: 'omitted',
    omittedCause: cause,
    reason,
    ...(cause === 'truncated' ? { truncated: true } : {}),
  };
}
function slottableLightChildren(host) {
  return [...host.childNodes].filter((node) => node.nodeType === 1 || node.nodeType === 3);
}
function inspectShadowTree(root) {
  const out = {
    nodes: 0, slots: 0, nestedHosts: 0, styleOwners: 0, truncated: false,
  };
  const first = shadowFirst.call(root);
  const pending = first ? [first] : [];
  while (pending.length) {
    if (out.nodes >= MAX_SHADOW_NODES_PER_ROOT) {
      out.truncated = true;
      return out;
    }
    const node = pending.pop();
    out.nodes += 1;
    if (node.nodeType === 3 && (node.nodeValue ?? '').length > MAX_SHADOW_TEXT_CHARS) {
      out.truncated = true;
      return out;
    }
    if (node instanceof window.HTMLSlotElement) out.slots += 1;
    if (node instanceof window.Element) {
      if (hasShadowTree(node)) out.nestedHosts += 1;
      if (node.localName === 'style' || node.localName === 'link') out.styleOwners += 1;
    }
    const next = shadowNext.call(node);
    const child = shadowFirst.call(node);
    if (next) pending.push(next);
    if (child) pending.push(child);
  }
  return out;
}
function shadowSheetOutput(kind, ownerPath, node, sheet, evidence) {
  const out = {
    kind,
    ...(ownerPath ? { ownerPath } : {}),
    ...(kind === 'link' ? { href: node?.getAttribute('href') ?? '' } : {}),
    media: stylesheetMedia(sheet, node),
    disabled: Boolean(sheet?.disabled ?? node?.disabled),
    status: evidence.status,
  };
  if (evidence.status === 'readable') {
    const cssText = String(evidence.cssText ?? '');
    if (cssText.length <= MAX_SHADOW_SHEET_CHARS) {
      out.cssText = cssText;
    } else {
      out.status = 'unreadable';
      out.reason = `shadow stylesheet exceeds the ${MAX_SHADOW_SHEET_CHARS}-character evidence bound`;
    }
  } else {
    out.reason = String(evidence.reason ?? `${kind} stylesheet is not readable`);
  }
  return out;
}
function collectShadowStylesheets(root, pathByNode, adopted) {
  const owners = [];
  const visit = (parent) => {
    for (const child of parent.childNodes) {
      if (child instanceof window.Element) {
        if (stylesheetOwner(child)) owners.push(child);
        visit(child);
      }
    }
  };
  visit(root);
  if (owners.length + adopted.length > MAX_SHADOW_SHEETS) {
    return { error: `shadow root exceeds the ${MAX_SHADOW_SHEETS}-stylesheet evidence bound` };
  }
  const sheets = [];
  let totalChars = 0;
  const pushSheet = (kind, node, sheet, evidence) => {
    const ownerPath = node ? pathByNode.get(node) : undefined;
    const out = shadowSheetOutput(kind, ownerPath, node, sheet, evidence);
    if (out.cssText) {
      totalChars += out.cssText.length;
      if (totalChars > MAX_SHADOW_SHEET_TOTAL_CHARS) {
        delete out.cssText;
        out.status = 'unreadable';
        out.reason = `shadow root exceeds the ${MAX_SHADOW_SHEET_TOTAL_CHARS}-character total stylesheet evidence bound`;
      }
    }
    sheets.push(out);
  };
  for (const node of owners) {
    const kind = node.localName;
    const sheet = node.sheet ?? null;
    const evidence = kind === 'link' ? linkedStylesheetEvidence(node, sheet) : styleElementEvidence(node, sheet);
    pushSheet(kind, node, sheet, evidence);
  }
  adopted.forEach((sheet) => {
    pushSheet('adopted', null, sheet, cssomStylesheetText(sheet));
  });
  return { sheets };
}
function collectShadowSlots(root, host, pathByNode) {
  const hostChildren = [...host.childNodes];
  if (hostChildren.length > MAX_SHADOW_LIGHT_CHILDREN) {
    return { error: `shadow host exceeds the ${MAX_SHADOW_LIGHT_CHILDREN}-light-child evidence bound` };
  }
  const slots = [];
  const visit = (parent) => {
    for (const child of parent.childNodes) {
      if (!(child instanceof window.Element)) continue;
      if (child instanceof window.HTMLSlotElement) {
        let assigned;
        try {
          assigned = slotAssignment.call(child, { flatten: false });
        } catch (error) {
          return { error: `slot assignment is unreadable: ${error instanceof Error ? error.message : String(error)}` };
        }
        const entries = [];
        for (const node of assigned) {
          if (!(node instanceof window.Element) && node.nodeType !== 3) {
            return { error: 'slot assignment contains a non-slottable node' };
          }
          const lightIndex = hostChildren.indexOf(node);
          if (lightIndex < 0) return { error: 'slot assignment does not identify a direct light child' };
          entries.push({
            kind: node.nodeType === 1 ? 'element' : 'text',
            lightIndex,
          });
        }
        slots.push({
          path: pathByNode.get(child),
          name: shadowAttribute.call(child, 'name') ?? '',
          assigned: entries,
        });
      }
      const nested = visit(child);
      if (nested) return nested;
    }
    return null;
  };
  const error = visit(root);
  if (error) return error;
  return { slots };
}
function shadowBoundary(host, insertedByTimer = false, exactTimeState = false) {
  const impl = idlUtils.implForWrapper(host)?._shadowRoot;
  if (!impl) return undefined;
  const root = idlUtils.wrapperForImpl(impl);
  const slotAssignmentMode = shadowSlotMode(root);
  if (shadowMode.call(root) !== 'open') {
    return {
      version: 1,
      mode: 'closed',
      slotAssignment: slotAssignmentMode,
      projection: 'omitted',
      omittedCause: 'closed',
    };
  }
  const inspection = inspectShadowTree(root);
  let adopted;
  try {
    adopted = Array.from(shadowAdopted.call(root) ?? []);
  } catch (error) {
    adopted = null;
    return shadowOmission({
      version: 1,
      mode: 'open',
      slotAssignment: slotAssignmentMode,
      nodes: inspection.nodes,
      slots: inspection.slots,
      nestedHosts: inspection.nestedHosts,
      styleOwners: inspection.styleOwners,
      lightChildCount: slottableLightChildren(host).length,
    }, 'unsupported', `adoptedStyleSheets is unreadable: ${error instanceof Error ? error.message : String(error)}`);
  }
  const boundary = {
    version: 1,
    mode: 'open',
    slotAssignment: slotAssignmentMode,
    projection: 'omitted',
    nodes: inspection.nodes,
    slots: inspection.slots,
    nestedHosts: inspection.nestedHosts,
    styleOwners: inspection.styleOwners,
    adoptedSheets: adopted.length,
    lightChildCount: slottableLightChildren(host).length,
  };
  if (inspection.truncated) {
    return shadowOmission(boundary, 'truncated', `shadow tree exceeds the ${MAX_SHADOW_NODES_PER_ROOT}-node or ${MAX_SHADOW_TEXT_CHARS}-character text evidence bound`);
  }
  if (inspection.nodes > shadowNodeBudget) {
    return shadowOmission(boundary, 'truncated', `shadow tree exceeds the ${MAX_SHADOW_NODES_PER_DOCUMENT}-node document evidence budget`);
  }
  if (slottableLightChildren(host).length > MAX_SHADOW_LIGHT_CHILDREN) {
    return shadowOmission(boundary, 'truncated', `shadow host exceeds the ${MAX_SHADOW_LIGHT_CHILDREN}-light-child evidence bound`);
  }

  shadowNodeBudget -= inspection.nodes;
  const pathByNode = new Map();
  const ordinals = new Map();
  const children = [...root.childNodes].map((child, childIndex) => {
    let path = '';
    if (child.nodeType === 1) {
      const tag = child.localName;
      const index = (ordinals.get(tag) ?? 0) + 1;
      ordinals.set(tag, index);
      path = `/${tag}[${index}]`;
    }
    const serialized = serializeShadowNode(child, insertedByTimer, exactTimeState, path, pathByNode);
    if (serialized) serialized.childIndex = childIndex;
    return serialized;
  }).filter(Boolean);
  const slotsEvidence = collectShadowSlots(root, host, pathByNode);
  if (slotsEvidence.error) {
    return shadowOmission(boundary, 'unsupported', slotsEvidence.error);
  }
  const sheetsEvidence = collectShadowStylesheets(root, pathByNode, adopted);
  if (sheetsEvidence.error) {
    return shadowOmission(boundary, 'unsupported', sheetsEvidence.error);
  }
  boundary.children = children;
  boundary.slotAssignments = slotsEvidence.slots;
  boundary.styleSheets = sheetsEvidence.sheets;
  boundary.projection = 'represented';

  const first = shadowFirst.call(root);
  if (boundary.nodes === 1 && boundary.adoptedSheets === 0 && boundary.nestedHosts === 0 && boundary.styleOwners === 0) {
    if (!boundary.slots) {
      const region = emptyLiveRegion(host, first);
      if (region) {
        boundary.projection = 'empty-live-region';
        boundary.region = region;
      }
    } else if (!shadowAttrs.call(first).length) {
      const assigned = slotAssignment.call(first);
      boundary.assigned = assigned.length;
      const slottables = slottableLightChildren(host);
      if (assigned.length === slottables.length) {
        let identical = true;
        for (const [index, child] of slottables.entries()) {
          if (child !== assigned[index]) identical = false;
        }
        if (identical) boundary.projection = 'default-slot';
      }
    }
  }
  return boundary;
}

const nodeRoot = window.Node.prototype.getRootNode;
function disconnectedHtml(element) {
  return element instanceof window.HTMLElement && !nodeConnected.call(element) &&
    nodeDocument.call(element) === window.document &&
    !(nodeRoot.call(element) instanceof window.ShadowRoot);
}
function measurementBoxFor(element, allowSizeOnly = false, readApi, registration) {
  const rectApi = readApi === 'getBoundingClientRect' || readApi === 'getClientRects' ? readApi : undefined;
  const disconnected = readApi && disconnectedHtml(element) ? true : undefined;
  const key = xpath(element);
  const index = takeLookupIndex();
  if (index < MAX_BOX_LOOKUPS) boxLookups.push({ element, xpath: key, registration, disconnected });
  let boxKey = key;
  const prior = layoutMeasurements.lookups[priorLookupIndex];
  // Keep the output index separate from the replay cursor. Do not skip any
  // occurrence involved in the pre-write snapshot or its companion read.
  if (rectObserver?.takeRecords().length) invalidateRepeatedRects();
  if (pendingRepeat && (pendingRepeat.cache !== repeatedRects || !currentRepeat(pendingRepeat.row))) {
    unsafeFallbackPaths.add(key);
    endLookupAlignment();
  }
  pendingRepeat = undefined;
  const repeatable = rectApi && boxLookupsAligned && prior && index < MAX_BOX_LOOKUPS &&
    element.isConnected && !hasElementScroll && !viewportScroll.x && !viewportScroll.y &&
    measurementReadCount > (layoutMeasurements.readTime?.index ?? -1);
  if (boxLookupsAligned && prior && prior.xpath === key && prior.disconnected === disconnected &&
      (!liveResizeEnabled || prior.registration === registration)) {
    advancePriorLookup();
    boxKey = typeof prior.settledXpath === 'string' ? prior.settledXpath : null;
  } else {
    const same = repeatable && repeatedRects.get(element);
    if (currentRepeat(same) && same.key === key && same.api === rectApi) {
      pendingRepeat = { cache: repeatedRects, row: same };
      return { key, box: same.box, lookupIndex: index, repeatOf: same.read };
    }
    // A rejected repeat must not recover the same stale geometry through a
    // raw path, even if the old node stayed at that path in the prior run.
    if (boxLookupsAligned && rectApi && measuredRectPaths.has(key)) unsafeFallbackPaths.add(key);
    endLookupAlignment();
    rectObserver?.disconnect();
    rectObserver = undefined;
    if (unsafeFallbackPaths.has(key) || !element.isConnected) boxKey = null;
  }
  if (disconnected) return { key, box: { hidden: true }, disconnected, lookupIndex: index };
  if (resizeCallbackBox) {
    const box = resizeCallbackBox(element, key);
    const usable = box?.sizeOnly ? allowSizeOnly : finiteMeasurement(box);
    return { key, box: usable ? box : null, lookupIndex: index, deliveryTime: true };
  }
  const box = boxKey === null ? null : layoutMeasurements.boxes[boxKey];
  // A settled scroll flow only schedules a check. Content may still be
  // inserted or resized between this operation and settle. Use the same
  // bounded document exchange as live rectangle reads, never a stale limit.
  if (box?.scrollFlow && registration === undefined) {
    const live = liveResizeEnabled && currentRectangle(element, key, 'flow');
    return { key, box: live?.scrollFlow ? live : null, lookupIndex: index, flowRead: true };
  }
  // Only aligned lookups may carry independent border dimensions. The
  // rectangle itself remains unknown for diagnostics and repeated reads.
  const rectSize = box?.sizeOnly === true && boxLookupsAligned &&
    readApi === 'getBoundingClientRect' ? box.rectSize : undefined;
  const usable = box?.sizeOnly === true ? allowSizeOnly && boxLookupsAligned : finiteMeasurement(box);
  return { key, box: usable ? box : null, rectSize, lookupIndex: index, repeatable: repeatable && boxLookupsAligned };
}
function rememberRectangle(element, api, found) {
  const { key, box } = found;
  if (found.repeatable && box && !found.readTime && !box.sizeOnly && !box.hidden && !box.inline) {
    if (!rectObserver) {
      rectObserver = new window.MutationObserver(invalidateRepeatedRects);
      rectObserver.observe(window.document, {
        subtree: true, attributes: true, childList: true, characterData: true,
      });
    }
    measuredRectPaths.add(key);
    repeatedRects.set(element, {
      key, box, api, read: measurementReadCount, revision: scrollStyleRevision, url: window.location.href,
    });
  }
}
function settledBoxLookups() {
  return boxLookups.map(({ element, xpath: readXpath, registration, disconnected,
    deliveryTime, measuredAtRead, metricAtRead, intersection, afterResize, textRun }) => {
    const settledXpath = element?.isConnected ? xpath(element) : null;
    return {
      disconnected, registration, deliveryTime, measuredAtRead, metricAtRead, textRun,
      // A removed target with no delivered observation cannot have
      // invalidated its own final box. Do not retry those pending reads.
      intersection: settledXpath !== readXpath && (intersection || (afterResize && settledXpath !== null)) || undefined,
      xpath: readXpath, settledXpath,
    };
  });
}
function roundedMeasurement(value) {
  return Number.isFinite(value) ? Math.round(value * 1000) / 1000 : undefined;
}
function rectMeasurementAnswer(rect) {
  const answer = {};
  for (const key of ['x', 'y', 'width', 'height', 'top', 'right', 'bottom', 'left']) {
    const value = roundedMeasurement(rect?.[key]);
    if (value !== undefined) answer[key] = value;
  }
  return Object.keys(answer).length ? answer : undefined;
}
function recordMeasurementRead(element, api, found, answer) {
  countMeasurementRead();
  rememberRectangle(element, api, found);
  sampleMeasurementRead(element, api, found, answer);
}
function sampleMeasurementRead(element, api, found, answer) {
  if (!found.box) {
    const prior = unresolvedMeasurementElements.get(element) ?? [];
    if (!prior.includes(api)) prior.push(api);
    unresolvedMeasurementElements.set(element, prior);
  }
  if (measurementReads.length < MAX_READ_SAMPLES) {
    measurementReads.push({ api, pendingReason: found.pendingReason, deliveryTime: found.deliveryTime, repeatOf: found.repeatOf, readTime: found.readTime, xpath: found.key, status: found.box ? 'known' : 'unknown', answer, lookupIndex: found.lookupIndex, metricUnavailable: found.metricUnavailable });
  } else {
    measurementReadsTruncated += 1;
  }
}
function rectObject(x, y, widthValue, heightValue) {
  return {
    x,
    y,
    width: widthValue,
    height: heightValue,
    top: y,
    right: x + widthValue,
    bottom: y + heightValue,
    left: x,
    toJSON() {
      return {
        x: this.x,
        y: this.y,
        width: this.width,
        height: this.height,
        top: this.top,
        right: this.right,
        bottom: this.bottom,
        left: this.left,
      };
    },
  };
}
function unknownRect() {
  return rectObject(NaN, NaN, NaN, NaN);
}
function transformNeedsVisualRect(element) {
  for (let current = element; current; current = current.parentElement) {
    const transform = `${current.style?.getPropertyValue?.('transform') ?? ''} ${current.getAttribute?.('transform') ?? ''}`.toLowerCase();
    if (/matrix\([^)]*\)/.test(transform)) {
      const values = /matrix\(([^)]*)\)/.exec(transform)?.[1].split(',').map((part) => Number(part.trim())) ?? [];
      if (values.length >= 4 && (Math.abs(values[0] - 1) > 1e-9 || Math.abs(values[1]) > 1e-9 || Math.abs(values[2]) > 1e-9 || Math.abs(values[3] - 1) > 1e-9)) return true;
    }
    if (/(scale|rotate|skew|matrix3d|perspective)\(/.test(transform)) return true;
  }
  return false;
}
// A settled grid can depend on the answer to an earlier rectangle read.
// Capture only the requested occurrence on a subsequent deterministic pass.
// Never substitute a pre-write box for unrelated reads at the same XPath.
let readTimeSnapshot;
function keepReadTimeSnapshot(snapshot) {
  readTimeSnapshot = snapshot;
}
let readTimeTarget;
let capturingReadTime = false;
function setCapturingReadTime(capturing) {
  capturingReadTime = capturing;
}
const rectanglePaths = new Set(layoutMeasurements.rectanglePaths ?? []);
let recoveredRectangle = false;
// Reading a real box can make a virtualized list mount more children.
// This set schedules work only. It never supplies coordinates.
const measuredParents = new WeakSet();
const movedIntersections = new Set(layoutMeasurements.movedIntersections ?? []);
const movedMetrics = new Set(layoutMeasurements.movedMetrics ?? []);
// A previous path only schedules work. The box must belong to the live
// document at this call, even if a new element now owns the path.
const rectangleLayouts = new Map();
let compactLayouts = layoutMeasurements.compactFeedback === true;
function limitCompactLayouts(fits) {
  compactLayouts &&= fits;
}
// Once the layout budget is full, a different attribute count rules out
// every recorded document without rebuilding paths, provenance or CSS.
// Equal counts never establish a hit. Only the full digest can do that.
const rectangleAttributeCounts = new Set();
function snapshotAttributeCount(tree) {
  let count = 0;
  const pending = [tree];
  while (pending.length) {
    const node = pending.pop();
    if (node.kind !== 'element') continue;
    count += Object.keys(node.attributes).length;
    for (const child of node.children) pending.push(child);
  }
  return count;
}
function liveAttributeCount(doc) {
  const walker = doc.createTreeWalker(doc.documentElement, 1 /* SHOW_ELEMENT */);
  let count = 0;
  for (let node = walker.currentNode; node; node = walker.nextNode()) {
    // serializeNode writes qualified names to a plain object. Namespaced
    // attributes may collide and the prototype setter stores no string.
    const names = new Set(node.getAttributeNames());
    names.delete('__proto__');
    count += names.size;
  }
  return count;
}
let deliveryPossible;
let rectangleAttempts = 0;
function spendRectangleAttempt() {
  rectangleAttempts += 1;
  return rectangleAttempts <= 128;
}
// Count denied live requests separately from reads of an unproven box.
// The retry can reach new paths after the original script would have thrown.
const rectangleMisses = { layoutLimit: 0, noReply: 0, missingBox: 0 };
let deliveryRectangle;
let deliveredRectangle;
function bindResizeDelivery(hooks) {
  ({ deliveryPossible, deliveryRectangle, deliveredRectangle } = hooks);
}
// Bound both the source document and the expanded metadata. Repeated paths
// and provenance can dwarf the HTML. Only the pipe representation is compressed.
const snapshotFrameLimit = 1_048_576;
const snapshotDecodedLimit = 8 * snapshotFrameLimit;
function snapshotLimit(doc) {
  if (doc.getElementsByTagName('*').length > 16_384) return 'delivery-element-limit';
  const html = doc.documentElement.outerHTML;
  if (html.length > 524_288) return 'delivery-html-limit';
  if (Buffer.byteLength(html) > snapshotFrameLimit) return 'delivery-byte-limit';
}
// A synchronous layout read can precede the mutation observer callback.
// Count the selected live nodes independently here. These partial counts
// only travel on measurement snapshots, never as final mutation evidence.
function liveDocumentCounts(doc) {
  if (!documentScriptsMode) return undefined;
  const counts = { runtimeOnlyLeafCount: 0, runtimeResourceHintCount: 0, runtimeAccessibilityCount: 0, runtimeContainerCount: 0, runtimeIconCount: 0 };
  for (const element of doc.querySelectorAll('*')) {
    if (shippedPaths.has(element)) continue;
    if (vectorReplacement(element) && element.localName === 'svg') counts.runtimeIconCount += 1;
    else if (runtimeOnlyLeaf(element)) counts.runtimeOnlyLeafCount += 1;
    else if (runtimeResourceHint(element)) counts.runtimeResourceHintCount += 1;
    else if (runtimeAccessibilityNode(element)) counts.runtimeAccessibilityCount += 1;
    else if (runtimeDocumentOwner(element)) counts.runtimeContainerCount += 1;
  }
  return counts;
}
function liveDocumentSnapshot(doc) {
  return { tree: serializeNode(doc.documentElement, false, true),
    stylesheets: collectStylesheets(), settledUrl: window.location.href,
    documentScripts: liveDocumentCounts(doc) };
}
function rectangleBytes(snapshot) {
  return JSON.stringify({ rectangle: true, targets: [], ...snapshot });
}
// A viewport notification checks many targets synchronously. The worker
// can reuse a live document layout only until control returns to the app.
// A nested scroll gets a separate batch and cannot revive the outer one.
let sweepBatch;
function clearSweepLayout() {
  sweepBatch?.observer.disconnect();
  sweepBatch = undefined;
}
const liveIntersections = { snapshots: 0, shared: 0, attemptLimit: 0, layoutLimit: 0 };
function saveSweepLayout(doc, digest, limited) {
  if (!checkingSweep) return;
  const observer = new window.MutationObserver(clearSweepLayout);
  observer.observe(doc, { attributes: true, childList: true, subtree: true, characterData: true });
  sweepBatch = { observer, digest, limited, revision: scrollStyleRevision,
    url: window.location.href, x: viewportScroll.x, y: viewportScroll.y };
}
// Reuse a proven live IntersectionObserver layout across later checks when every
// intervening DOM mutation is proven layout-equivalent for unaffected targets:
// - non-empty-to-non-empty text mutations strictly inside a proven fixed
//   `contain: content` subtree (no layout effect outside that subtree);
// - non-presentational attribute or `class` mutations excluded from layout-affecting
//   rules by a complete compiled CSS cascade (subtree-visual transforms/animations
//   invalidate only the mutated element's own subtree).
// Any structural DOM change, CSSOM/control/URL change, unproven scroll, or
// potentially layout-affecting attribute/class invalidates the saved layout.
let equivalentLayout;
function clearEquivalentLayout() {
  equivalentLayout?.observer.disconnect();
  equivalentLayout = undefined;
}
function isSafeNonPresentationalAttribute(name) {
  if (!name) return false;
  if (name.startsWith('data-') || name.startsWith('aria-')) return true;
  return name === 'no-intersect' || name === 'role' || name === 'title';
}
function indexDocumentElements(root, containedPaths) {
  const elements = new WeakMap();
  const containedRoots = new Set();
  if (!root || root.nodeType !== 1) return { elements, containedRoots };
  const visit = (el, path) => {
    elements.set(el, path);
    if (containedPaths.has(path)) containedRoots.add(el);
    const counts = Object.create(null);
    for (let child = el.firstElementChild; child; child = child.nextElementSibling) {
      const tag = child.localName;
      const index = (counts[tag] ?? 0) + 1;
      counts[tag] = index;
      visit(child, `${path}/${tag}[${index}]`);
    }
  };
  visit(root, `/${root.localName}[1]`);
  return { elements, containedRoots };
}
function containedAncestor(node, containedRoots) {
  if (!containedRoots.size) return null;
  let cur = node?.nodeType === 1 ? node : node?.parentElement;
  while (cur) {
    if (containedRoots.has(cur)) return cur;
    cur = cur.parentElement;
  }
  return null;
}
function isNonEmptyText(text) {
  return typeof text === 'string' && text.trim().length > 0;
}
function classTokens(value) {
  if (!value) return new Set();
  return new Set(String(value).split(/[\t\n\f\r ]+/).filter(Boolean));
}
function processEquivalentRecords(state, records) {
  if (state.revision !== scrollStyleRevision ||
      state.controlRevision !== controlStateRevision ||
      state.url !== window.location.href) {
    return false;
  }
  if (!records.length) return true;
  const {
    containedRoots, mutatedContainedRoots, invalidatedSubtrees,
    attributesComplete, layoutAttributes, subtreeVisualAttributes,
    layoutClasses, subtreeVisualClasses,
  } = state;
  const addedTimings = new Set();
  for (const record of records) {
    if (record.type === 'characterData') {
      const ownerTag = record.target?.parentElement?.localName;
      if (ownerTag === 'style' || ownerTag === 'script' || ownerTag === 'textarea' || ownerTag === 'title') {
        return false;
      }
      const container = containedAncestor(record.target, containedRoots);
      if (!container) return false;
      if (!isNonEmptyText(record.oldValue) || !isNonEmptyText(record.target?.data)) return false;
      mutatedContainedRoots.add(container);
      continue;
    }
    if (record.type === 'childList') {
      const ownerTag = record.target?.localName;
      if (ownerTag === 'style' || ownerTag === 'script' || ownerTag === 'textarea' || ownerTag === 'title') {
        return false;
      }
      const container = containedAncestor(record.target, containedRoots);
      if (!container || record.target === container) return false;
      const added = [...record.addedNodes];
      const removed = [...record.removedNodes];
      if (!added.length || !removed.length) return false;
      if (!added.every(n => n.nodeType === 3) || !removed.every(n => n.nodeType === 3)) return false;
      const oldText = removed.map(n => n.data ?? '').join('');
      const newText = added.map(n => n.data ?? '').join('');
      if (!isNonEmptyText(oldText) || !isNonEmptyText(newText)) return false;
      mutatedContainedRoots.add(container);
      continue;
    }
    if (record.type === 'attributes') {
      if (!attributesComplete) return false;
      const target = record.target;
      if (!(target instanceof window.HTMLElement)) return false;
      const attr = String(record.attributeName ?? '').toLowerCase();
      if (record.attributeNamespace) return false;
      // Scroll handlers may rewrite the same class on every tick. Check
      // each old value against the exact string, including whitespace and
      // order, before invalidating for selectors such as [class].
      if (attr === 'class' && record.oldValue === target.getAttribute('class')) continue;
      if (layoutAttributes.has(attr)) return false;
      if (subtreeVisualAttributes.has(attr)) invalidatedSubtrees.add(target);
      if (attr === 'class') {
        const oldTokens = classTokens(record.oldValue);
        const newTokens = classTokens(target.getAttribute('class'));
        let subtreeVisual = false;
        for (const token of oldTokens) {
          if (!newTokens.has(token)) {
            if (layoutClasses.has(token)) return false;
            if (subtreeVisualClasses.has(token)) subtreeVisual = true;
          }
        }
        for (const token of newTokens) {
          if (!oldTokens.has(token)) {
            if (layoutClasses.has(token)) return false;
            if (subtreeVisualClasses.has(token)) subtreeVisual = true;
          }
        }
        if (subtreeVisual) invalidatedSubtrees.add(target);
        continue;
      }
      if (attr === 'style' && state.animationPreservesLayout) {
        // A newly added inline declaration list cannot have removed layout
        // properties. Inspect the final CSSOM once for the whole synchronous
        // batch. A delay changes when a transition starts, not its target.
        if (addedTimings.has(target)) continue;
        if (record.oldValue !== null) return false;
        const style = target.style;
        if (!style.length || style.cssText !== target.getAttribute('style')) return false;
        for (let i = 0; i < style.length; i++) {
          const property = style.item(i);
          // CSSOM may expand animation-delay into start and end longhands.
          if (property !== 'animation-delay' && property !== 'animation-delay-start' &&
              property !== 'animation-delay-end' && property !== 'transition-delay') return false;
        }
        addedTimings.add(target);
        invalidatedSubtrees.add(target);
        continue;
      }
      if (!isSafeNonPresentationalAttribute(attr)) return false;
      continue;
    }
    return false;
  }
  return true;
}
function validateEquivalentLayout() {
  const state = equivalentLayout;
  if (!state) return null;
  if (!processEquivalentRecords(state, state.observer.takeRecords())) {
    clearEquivalentLayout();
    return null;
  }
  return state;
}
function isElementInvalidated(state, element) {
  for (const bad of state.invalidatedSubtrees) {
    if (bad === element || bad.contains(element)) return true;
  }
  for (const root of state.mutatedContainedRoots) {
    if (element !== root && root.contains(element)) return true;
  }
  return false;
}
function saveEquivalentLayout(doc, digest, reply) {
  const inv = reply?._invariance;
  clearEquivalentLayout();
  if (!inv || typeof inv !== 'object') return;
  const containedPaths = new Set(Array.isArray(inv.containedSubtrees) ? inv.containedSubtrees : []);
  const { elements, containedRoots } = indexDocumentElements(doc.documentElement, containedPaths);
  const state = {
    digest,
    boxes: reply,
    elements,
    containedRoots,
    mutatedContainedRoots: new Set(),
    invalidatedSubtrees: new Set(),
    attributesComplete: inv.attributesComplete === true,
    animationPreservesLayout: inv.animationPreservesLayout === true,
    layoutAttributes: new Set(Array.isArray(inv.layoutAttributes) ? inv.layoutAttributes : []),
    subtreeVisualAttributes: new Set(Array.isArray(inv.subtreeVisualAttributes) ? inv.subtreeVisualAttributes : []),
    layoutClasses: new Set(Array.isArray(inv.layoutClasses) ? inv.layoutClasses : []),
    subtreeVisualClasses: new Set(Array.isArray(inv.subtreeVisualClasses) ? inv.subtreeVisualClasses : []),
    revision: scrollStyleRevision,
    controlRevision: controlStateRevision,
    url: window.location.href,
    observer: null,
  };
  state.observer = new window.MutationObserver((records) => {
    if (equivalentLayout !== state) return;
    if (!processEquivalentRecords(state, records)) clearEquivalentLayout();
  });
  state.observer.observe(doc, {
    attributes: true,
    attributeOldValue: true,
    childList: true,
    subtree: true,
    characterData: true,
    characterDataOldValue: true,
  });
  equivalentLayout = state;
}
function reuseEquivalentIntersectionBox(element, key) {
  const state = validateEquivalentLayout();
  if (!state) return undefined;
  if (state.elements.get(element) !== key) return undefined;
  if (isElementInvalidated(state, element)) return undefined;
  if (hasElementScroll) {
    for (let p = element.parentElement; p; p = p.parentElement) {
      if (scrolledElements.has(p) && (p.scrollLeft || p.scrollTop) && !currentScrollEvidence(p)) {
        return undefined;
      }
    }
  }
  if (!Object.prototype.hasOwnProperty.call(state.boxes, key)) {
    // Scheduled intersection targets are always retained by rectangle_reply when proven.
    // An absent key in an invariant snapshot means the target is still unproven — return
    // null instead of spending another snapshot on the same unproven target.
    return movedIntersections.has(key) ? null : undefined;
  }
  const box = state.boxes[key];
  return finiteMeasurement(box) && !box.sizeOnly ? box : null;
}
// Synchronous sibling reads can share one live layout until the first
// mutation, stylesheet change, navigation, scroll or microtask boundary.
// A byte-identical replacement is still a different element.
let siblingBatch;
function clearSiblingLayout() {
  siblingBatch?.observer.disconnect();
  siblingBatch = undefined;
}
function saveSiblingLayout(doc, parent, boxes) {
  clearSiblingLayout();
  if (!boxes || parent.children.length > 256) return;
  const clear = () => {
    batch.observer.disconnect();
    if (siblingBatch === batch) siblingBatch = undefined;
  };
  const batch = {
    parent, elements: new WeakSet(parent.children), boxes, revision: scrollStyleRevision,
    url: window.location.href, x: viewportScroll.x, y: viewportScroll.y,
    observer: new window.MutationObserver(clear),
  };
  batch.observer.observe(doc, { attributes: true, childList: true, subtree: true, characterData: true });
  siblingBatch = batch;
  queueMicrotask(clear);
}
let checkingSweep = false;
function setCheckingSweep(checking) {
  checkingSweep = checking;
}
// Once the requested occurrence (including its companion) has passed
// without capturing a sample, the reservation cannot serve that request.
// Release capacity only, never an answer from another occurrence.
function needsPrewriteSample() {
  const request = layoutMeasurements.readTime;
  if (!request || request.box) return false;
  return !compactLayouts || !!readTimeSnapshot ||
    measurementReadCount < request.index + (request.pair ? 1 : 0);
}
function currentRectangle(element, key, purpose = 'rectangle') {
  const siblings = purpose === 'siblings';
  const flowRead = purpose === 'flow';
  const observation = purpose === 'intersection';
  const extentOnly = purpose === 'extent';
  const doc = window.document;
  if (!element.isConnected || element.ownerDocument !== doc || element.getRootNode() !== doc ||
      (hasElementScroll && !flowRead && !observation) || (!observation && !siblings && (viewportScroll.x || viewportScroll.y)) || capturingReadTime) return null;
  if (siblings && siblingBatch) {
    const batch = siblingBatch;
    if (batch.parent === element.parentElement && batch.elements.has(element) &&
        batch.revision === scrollStyleRevision && batch.url === window.location.href &&
        batch.x === viewportScroll.x && batch.y === viewportScroll.y && !batch.observer.takeRecords().length) {
      const box = batch.boxes[key];
      return finiteMeasurement(box) && !box.sizeOnly ? box : null;
    }
    clearSiblingLayout();
  }
  if (observation && sweepBatch) {
    if (sweepBatch.observer.takeRecords().length || sweepBatch.revision !== scrollStyleRevision ||
        sweepBatch.url !== window.location.href || sweepBatch.x !== viewportScroll.x || sweepBatch.y !== viewportScroll.y) {
      clearSweepLayout();
    } else {
      liveIntersections.shared++;
      const { digest, limited } = sweepBatch;
      // A delivery reply is keyed by both position and object identity.
      // Even a failed lookup may share the budget decision, never a box.
      const box = limited ? deliveredRectangle(element, key, digest) : rectangleLayouts.get(digest)?.[key];
      if (finiteMeasurement(box) && !box.sizeOnly) return box;
      if (limited) liveIntersections.layoutLimit++;
      return null;
    }
  }
  if (observation && equivalentLayout) {
    const reused = reuseEquivalentIntersectionBox(element, key);
    if (reused !== undefined) {
      liveIntersections.shared++;
      return reused;
    }
  }
  if (extentOnly && equivalentLayout) {
    const state = validateEquivalentLayout();
    if (state && !state.invalidatedSubtrees.size && state.elements.get(element) === key && !isElementInvalidated(state, element)) {
      const extent = state.boxes[key]?.pageExtent;
      if (Number.isFinite(extent)) return extent;
    }
  }
  if (!spendRectangleAttempt()) {
    if (observation) liveIntersections.attemptLimit++;
    return null;
  }
  if (observation) liveIntersections.snapshots++;
  if ((flowRead || observation) && hasElementScroll) {
    for (let p = element.parentElement; p; p = p.parentElement) {
      if (scrolledElements.has(p) && (p.scrollLeft || p.scrollTop) && !currentScrollEvidence(p)) return null;
    }
  }
  try {
    setCapturingReadTime(true);
    if (snapshotLimit(doc)) return null;
    const sampling = needsPrewriteSample();
    // Preserve the four-frame sampling pass and six-frame retry. A failed
    // dimension write may need a longer chain of small exact documents.
    const extended = compactLayouts && (purpose === 'rectangle' || purpose === 'clientSize') && !sampling;
    let full = rectangleLayouts.size >= (sampling ? 4 : extended ? 12 : 6);
    const retryRead = layoutMeasurements.followRectangleReads && purpose === 'rectangle';
    if ((observation || retryRead) && full && !deliveryPossible() &&
        !rectangleAttributeCounts.has(liveAttributeCount(doc))) {
      // A negative match is valid for this call only. A later script may
      // restore a previous document and must still get a fresh digest check.
      if (observation) {
        saveSweepLayout(doc, null, true);
        liveIntersections.layoutLimit++;
        liveIntersections.skippedSerialization = (liveIntersections.skippedSerialization ?? 0) + 1;
      } else {
        rectangleMisses.layoutLimit++;
      }
      return null;
    }
    const snapshot = liveDocumentSnapshot(doc);
    const bytes = rectangleBytes(snapshot);
    const size = Buffer.byteLength(bytes);
    if (size > snapshotDecodedLimit) return null;
    if (size > 524288 && rectangleLayouts.size >= 6) full = true;
    const digest = createHash('sha256').update(bytes).digest('hex');
    // A queued observer for this exact element can share its live request.
    // Delivery still rechecks the document digest and registration identity.
    if (purpose === 'clientSize' && compactLayouts && !sampling && !rectangleLayouts.has(digest)) {
      const shared = deliveryRectangle(element, key, snapshot, digest, true);
      if (shared?.sizeOnly && Number.isFinite(shared.clientWidth)) return shared;
    }
    // Resize delivery may already have measured this exact document.
    // Check both the digest and element identity before spending a layout.
    if (observation && !rectangleLayouts.has(digest)) {
      const delivered = deliveredRectangle(element, key, digest);
      if (finiteMeasurement(delivered) && !delivered.sizeOnly) return delivered;
    }
    if (!rectangleLayouts.has(digest)) {
      if (full) {
        if (extentOnly) return null;
        const box = sampling ? null : deliveryRectangle(element, key, snapshot, digest);
        if (observation) saveSweepLayout(doc, digest, true);
        if (finiteMeasurement(box) && !box.sizeOnly) return box;
        if (observation) liveIntersections.layoutLimit++;
        if (retryRead) rectangleMisses.layoutLimit++;
        return null;
      }
      // Reserve two layouts for branches reached after pre-write sampling.
      // Count failed exchanges against the frame limit too.
      limitCompactLayouts(size <= 524288);
      rectangleAttributeCounts.add(snapshotAttributeCount(snapshot.tree));
      rectangleLayouts.set(digest, null);
      // A live answer may have unlocked a new call site. Carry its path as
      // reply priority only. It must not change the document digest, and
      // a repeated read of this document cannot spend a second layout.
      const dependent = purpose === 'clientSize' || layoutMeasurements.followRectangleReads &&
        rectanglePaths.has(key) && !layoutMeasurements.rectanglePaths?.includes(key);
      // Timing is reply metadata only. It never earns another layout for a digest.
      const initialIntersection = observation && state.virtualClock === true && virtualNow === 0;
      const request = dependent || initialIntersection ? rectangleBytes({
        ...snapshot, ...(dependent ? { rectanglePath: key } : {}),
        ...(initialIntersection ? { initialIntersection: true } : {}),
      }) : bytes;
      rectangleLayouts.set(digest, requestLayoutSnapshot(request));
    }
    if (siblings) saveSiblingLayout(doc, element.parentElement, rectangleLayouts.get(digest));
    if (observation) saveSweepLayout(doc, digest, false);
    const reply = rectangleLayouts.get(digest);
    if ((observation || extentOnly) && reply) saveEquivalentLayout(doc, digest, reply);
    const box = reply?.[key];
    if (retryRead && (!finiteMeasurement(box) || box.sizeOnly)) {
      if (reply) rectangleMisses.missingBox++;
      else rectangleMisses.noReply++;
    }
    if (purpose === 'clientSize' && box?.sizeOnly && Number.isFinite(box.clientWidth)) return box;
    if (extentOnly) return Number.isFinite(box?.pageExtent) ? box.pageExtent : null;
    return finiteMeasurement(box) && !box.sizeOnly ? box : null;
  } catch {
    return null;
  } finally {
    setCapturingReadTime(false);
  }
}
// Repeated measurements of a single out-of-flow text leaf can have the
// same XPath and different glyphs. Previous runs schedule strings only.
// Each group starts with the live document, including the current CSS.
const probeTexts = new Set();
const probeWords = new Set();
const seenProbePaths = new Set();
const repeatedProbePaths = new Set();
const scheduledProbePaths = new Set(layoutMeasurements.probePaths ?? []);
let textBatch;
function probeText(element) {
  if (element.parentElement !== window.document.body || !['span', 'div', 'p'].includes(element.localName) ||
      element.namespaceURI !== 'http://www.w3.org/1999/xhtml' || element.childNodes.length > 1 ||
      (element.firstChild && element.firstChild.nodeType !== 3) || element.style?.position !== 'absolute' ||
      element.style.whiteSpace !== 'pre' || !element.style.left || !element.style.top) return null;
  return element.firstChild?.data ?? '';
}
// At capacity the previous pass can contain phrases that are no longer
// read after reflow. Keep the current pass's observed runs first, then
// separators and candidate words, then the rest of the prior dictionary.
// Only a measured box from this snapshot can answer the read.
function liveProbeRuns(text, scheduled) {
  if (scheduled.length !== 256) return scheduled;
  const runs = new Set([text]);
  function add(values) {
    for (const value of values) {
      if (runs.size >= 256) break;
      runs.add(value);
    }
  }
  add(probeTexts);
  add([' ', '\u00a0']);
  add(probeWords);
  for (const phrase of scheduled) {
    if (runs.size >= 256) break;
    if (/[ \t\n\r]/.test(phrase)) add(phrase.split(/[ \t\n\r]+/).filter(Boolean));
  }
  add(scheduled);
  return [...runs];
}
// The bridge proves absolute document coordinates for this direct body
// child. measuredRectFrom subtracts the live viewport scroll exactly once.
// Element scrolls and unproven containing blocks remain unsupported.
function textRectangle(element, key, text) {
  const doc = window.document;
  if (!liveResizeEnabled || !layoutMeasurements.probeTexts?.length || text.length > 128 ||
      /[\r\n\t]/u.test(text) || capturingReadTime || hasElementScroll ||
      !element.isConnected || element.ownerDocument !== doc) return null;
  const changed = textBatch?.observer.takeRecords().some(row =>
    !(row.target === element && row.type === 'attributes' && row.attributeName === 'style' &&
      textBatch.style === element.getAttribute('style')) &&
    !(row.target === element && row.type === 'childList' &&
      [...row.addedNodes, ...row.removedNodes].every(node => node.nodeType === 3)) &&
    !(row.type === 'characterData' && row.target === element.firstChild));
  if (!textBatch || changed || textBatch.element !== element || textBatch.key !== key ||
      textBatch.revision !== scrollStyleRevision || textBatch.url !== window.location.href ||
      textBatch.scrollX !== viewportScroll.x || textBatch.scrollY !== viewportScroll.y) {
    textBatch?.observer.disconnect();
    textBatch = undefined;
    const sampling = layoutMeasurements.readTime && !layoutMeasurements.readTime.box;
    if (!spendRectangleAttempt() || rectangleLayouts.size >= (sampling ? 4 : 6)) return null;
    try {
      setCapturingReadTime(true);
      if (snapshotLimit(doc)) return null;
      const runs = liveProbeRuns(text, layoutMeasurements.probeTexts);
      const bytes = JSON.stringify({ rectangle: true, targets: [key], probeTexts: runs,
        ...liveDocumentSnapshot(doc) });
      if (Buffer.byteLength(bytes) > snapshotDecodedLimit) return null;
      const digest = createHash('sha256').update(bytes).digest('hex');
      if (!rectangleLayouts.has(digest)) {
        limitCompactLayouts(Buffer.byteLength(bytes) <= 524288);
        rectangleLayouts.set(digest, null);
        rectangleLayouts.set(digest, requestLayoutSnapshot(bytes));
      }
      const batch = { element, key, style: element.getAttribute('style'), revision: scrollStyleRevision, url: window.location.href,
        scrollX: viewportScroll.x, scrollY: viewportScroll.y, boxes: rectangleLayouts.get(digest) };
      batch.observer = new window.MutationObserver(() => {
        batch.observer.disconnect();
        if (textBatch === batch) textBatch = undefined;
      });
      batch.observer.observe(doc, { subtree: true, childList: true, attributes: true, characterData: true });
      textBatch = batch;
    } catch {
      return null;
    } finally {
      setCapturingReadTime(false);
    }
  }
  const box = Object.hasOwn(textBatch.boxes ?? {}, text) ? textBatch.boxes[text] : null;
  return finiteMeasurement(box) ? box : null;
}
function rectangleLookup(element, api) {
  const previousLookup = layoutMeasurements.lookups[priorLookupIndex];
  const found = measurementBoxFor(element, false, api);
  if (found.disconnected) return found;
  const text = probeText(element);
  // A diagnostic sample can fill before the first text rectangle. Discovery
  // needs the lookup ordinal for convergence, not a published diagnostic row.
  if (text !== null) {
    // An untracked text run cannot prove which string the settled box sized.
    if (found.key.length > 512 || found.lookupIndex >= MAX_BOX_LOOKUPS ||
        (seenProbePaths.has(found.key) && repeatedProbePaths.size >= 256 &&
         !repeatedProbePaths.has(found.key) && !scheduledProbePaths.has(found.key))) {
      return { ...found, box: null, repeatable: false };
    }
    if (seenProbePaths.has(found.key)) repeatedProbePaths.add(found.key);
    seenProbePaths.add(found.key);
    if (text.length <= 128 && probeTexts.size < 256) {
      probeTexts.add(text);
      // A later pass may measure words individually after line breaking.
      // These are only glyph runs to shape, never extra application reads.
      for (const word of text.split(/[ \t\n\r]+/)) {
        if (word && probeWords.size < 256) probeWords.add(word);
      }
    }
  }
  if (scheduledProbePaths.has(found.key)) {
    const box = text === null ? null : textRectangle(element, found.key, text);
    // Convergence must include the string ordinal and its measured geometry.
    // Keep the temporary string dictionary out of the published read records.
    if (boxLookups[found.lookupIndex]) {
      const ordinal = layoutMeasurements.probeTexts?.indexOf(text);
      const identity = ordinal === -1 && box ? createHash('sha256').update(text).digest('hex') : ordinal;
      boxLookups[found.lookupIndex].textRun = [identity,
        box ? box.x - viewportScroll.x : null, box ? box.y - viewportScroll.y : null, box?.width, box?.height];
    }
    return { ...found, box, repeatable: false, readTime: box ? true : undefined };
  }
  if (found.deliveryTime || found.flowRead) return found;
  if (liveResizeEnabled && movedMetrics.has(found.key) && !capturingReadTime) {
    return liveMetric(element, found);
  }
  const wasMeasured = boxLookupsAligned && previousLookup?.measuredAtRead && previousLookup.xpath === found.key;
  // A script that threw on its first unknown rectangle can now reach a
  // second read. Only the independent retry can schedule it. The same
  // snapshot and lookup budgets apply, and no prior geometry is reused.
  if (layoutMeasurements.followRectangleReads && recoveredRectangle &&
      api === 'getBoundingClientRect' && !found.box && !capturingReadTime &&
      rectanglePaths.size < 256 && boxLookups[found.lookupIndex]) {
    rectanglePaths.add(found.key);
  }
  if (liveResizeEnabled && rectanglePaths.has(found.key) && (!found.box || wasMeasured) && !capturingReadTime) {
    const box = currentRectangle(element, found.key);
    if (box || wasMeasured) {
      if (box && api === 'getBoundingClientRect') recoveredRectangle = true;
      if (boxLookups[found.lookupIndex]) boxLookups[found.lookupIndex].measuredAtRead = true;
      return { ...found, box, readTime: box ? true : undefined };
    }
  }
  if (liveResizeEnabled && api === 'getBoundingClientRect' && !capturingReadTime &&
      element.parentElement && element.isConnected && !layoutMeasurements.readTime) {
    if (found.box && !found.box.hidden && !found.box.inline) measuredParents.add(element.parentElement);
    // Reserve the live layout budget for the flow. Transient out-of-flow
    // probes can create an extra document for every item in a long list.
    if (!found.box && measuredParents.has(element.parentElement) &&
        !['absolute', 'fixed'].includes(element.style?.position)) {
      const box = currentRectangle(element, found.key, 'siblings');
      // Viewport offsets are subtracted exactly once by measuredRectFrom.
      // Fixed or sticky ancestors can make that subtraction unsafe.
      if (box && !((viewportScroll.x || viewportScroll.y) && box.viewportAnchored)) {
        return { ...found, box, readTime: true, repeatable: false };
      }
    }
  }
  const request = layoutMeasurements.readTime;
  if (!request || capturingReadTime) return found;
  // Preserve unresolved earlier reads across replay. Later settled answers
  // can depend on this very snapshot and cannot prove its input state.
  const priorUnknown = request.box && request.unknownPrefix?.[measurementReadCount];
  if (boxLookupsAligned && priorUnknown?.api === api && priorUnknown.xpath === found.key)
    return { ...found, box: null };
  const previous = request.previousBox && measurementReadCount + 2 === request.index &&
    api === 'getBoundingClientRect' && found.key === request.previousXpath;
  if (!previous && found.key !== request.xpath) return found;
  const first = measurementReadCount + 1 === request.index && api === request.api;
  const companion = request.pair && measurementReadCount === request.index &&
    api === 'getClientRects' && element === readTimeTarget;
  if (!first && !companion && !previous) return found;
  // A later settled box can itself depend on the replayed answer. Do not
  // substitute that box when the pre-write document stops matching.
  const unproven = request.box ? { ...found, box: null } : found;
  if (!boxLookupsAligned || !element.isConnected || hasElementScroll ||
      viewportScroll.x || viewportScroll.y || dimensionWritesTruncated) return unproven;
  const prior = request.priorWrites ?? [];
  if (dimensionWrites.length !== prior.length || dimensionWrites.some((write, i) =>
    write.property !== prior[i]?.property || write.afterRead !== prior[i]?.afterRead ||
    write.precedingNonFiniteRead !== prior[i]?.precedingNonFiniteRead)) return unproven;
  try {
    setCapturingReadTime(true);
    const doc = window.document;
    if (snapshotLimit(doc)) return unproven;
    const snapshot = liveDocumentSnapshot(doc);
    const bytes = JSON.stringify(snapshot);
    if (Buffer.byteLength(bytes) > 1048576) return unproven;
    const digest = createHash('sha256').update(bytes).digest('hex');
    if (!request.box) {
      if (first && !found.box) keepReadTimeSnapshot({ ...snapshot, digest });
      return unproven;
    }
    const box = previous ? request.previousBox : request.box;
    if (request.digest !== digest || !finiteMeasurement(box)) return unproven;
    if (first) readTimeTarget = element;
    return { ...found, box, readTime: true };
  } catch {
    // An unavailable snapshot cannot authorize a measurement.
    return unproven;
  } finally {
    setCapturingReadTime(false);
  }
}
function measuredRect(element, api) {
  return measuredRectFrom(element, api, rectangleLookup(element, api));
}
function measuredRectFrom(element, api, found) {
  if (found.box?.hidden) {
    // No associated box. Chrome reports an empty rectangle at the origin.
    const rect = rectObject(0, 0, 0, 0);
    recordMeasurementRead(element, api, found, rectMeasurementAnswer(rect));
    return rect;
  }
  const useVisual = found.box && (transformNeedsVisualRect(element) || found.box.visualRectRequired === true);
  const offset = elementScrollOffset(element);
  const box = !offset || (useVisual && found.box.visualStatus === 'unresolved') ? null : found.box;
  if (!box) {
    recordMeasurementRead(element, api, { ...found, box });
    noteNonFiniteLayoutAnswer(element, api);
    const size = found.rectSize;
    if (size && !found.box && api === 'getBoundingClientRect' && !transformNeedsVisualRect(element) &&
        [size.width, size.height].every(value => Number.isFinite(value) && value >= 0)) {
      return rectObject(NaN, NaN, size.width, size.height);
    }
    return unknownRect();
  }
  const visual = useVisual && box.visualStatus !== 'unresolved';
  const rect = rectObject(
    (visual ? (box.visualX ?? box.x) : box.x) - viewportScroll.x - offset.x,
    (visual ? (box.visualY ?? box.y) : box.y) - viewportScroll.y - offset.y,
    visual ? (box.visualWidth ?? box.width) : box.width,
    visual ? (box.visualHeight ?? box.height) : box.height,
  );
  recordMeasurementRead(element, api, { ...found, box }, rectMeasurementAnswer(rect));
  return rect;
}
function liveMetric(element, found) {
  const box = currentRectangle(element, found.key);
  if (boxLookups[found.lookupIndex]) boxLookups[found.lookupIndex].measuredAtRead = true;
  return { ...found, box, repeatable: false, readTime: box ? true : undefined };
}
// Integer DOM metrics come precomputed with each proven box (pixel-snapped as Chrome
// reports them). A metric the box does not carry is unproven and answers NaN.
function measuredNumber(element, api) {
  const sizeOnly = api === 'offsetWidth' || api === 'offsetHeight';
  const client = api === 'clientWidth' || api === 'clientHeight';
  const sizeProbe = client && element !== window.document.documentElement;
  let found = measurementBoxFor(element, sizeOnly || sizeProbe, api);
  // A settled size schedules a live check only. Mutations can change the
  // grid or its available space while the element keeps exactly the same path.
  if (sizeProbe && found.box?.sizeOnly) {
    const box = liveResizeEnabled && boxLookupsAligned && Number.isFinite(found.box[api])
      ? currentRectangle(element, found.key, 'clientSize') : null;
    found = { ...found, box, readTime: box ? true : undefined };
  }
  const viewportClient = client && element === window.document.documentElement &&
    window.document.compatMode === 'CSS1Compat';
  if ((sizeOnly || client) && liveResizeEnabled && !capturingReadTime &&
      !found.disconnected && !found.flowRead && !found.deliveryTime &&
      (movedMetrics.has(found.key) ||
       (layoutMeasurements.followRectangleReads && recoveredRectangle && !viewportClient &&
        !found.box && found.key.length <= 512 && boxLookups[found.lookupIndex] &&
        (rectanglePaths.has(found.key) || rectanglePaths.size < 256)))) {
    // A successful rectangle can unlock a size read before the next
    // mutation. Only a fresh full box can supply its pixel-snapped metric.
    if (layoutMeasurements.followRectangleReads) rectanglePaths.add(found.key);
    found = liveMetric(element, found);
    if (boxLookups[found.lookupIndex]) {
      boxLookups[found.lookupIndex].metricAtRead = [api, found.box?.[api] ?? null];
    }
  }
  let value = found.disconnected ? 0 : found.box?.[api];
  let proofBox = found.box;
  // A settled document only schedules a fresh measurement. Appending a
  // sibling can change the scrolling area without moving the root itself.
  if (element === window.document.documentElement && (api === 'scrollWidth' || api === 'scrollHeight')) {
    const field = api === 'scrollWidth' ? 'viewportScrollWidth' : 'viewportScrollHeight';
    proofBox = documentParsingMode(window.document) === 'no-quirks' && liveResizeEnabled &&
      rectanglePaths.has(found.key) && Number.isFinite(found.box?.[field])
      ? currentRectangle(element, found.key) : null;
    value = proofBox?.[field];
    viewportScrollReads[api === 'scrollWidth' ? 'width' : 'height']++;
    if (!Number.isFinite(value)) viewportScrollReads[api === 'scrollWidth' ? 'unknownWidth' : 'unknownHeight']++;
    if (boxLookups[found.lookupIndex]) boxLookups[found.lookupIndex].metricAtRead = [api, value ?? null];
  }
  // CSSOM View §7.1: in standards mode the root element's client width and height are
  // the viewport dimensions excluding scrollbars, independent of the root element's own
  // CSS box. The reference engine runs without scrollbars, so they equal the inner size.
  if (element === window.document.documentElement && window.document.compatMode === 'CSS1Compat') {
    if (api === 'clientWidth') value = width;
    if (api === 'clientHeight') value = height;
    if (api === 'clientWidth' || api === 'clientHeight') {
      proofBox ??= { viewportRootClientArea: true };
    }
  }
  if (typeof value !== 'number' || !Number.isFinite(value)) value = NaN;
  const known = Number.isFinite(value) ? { ...found, box: proofBox } : { ...found, box: null, metricUnavailable: found.box ? true : undefined };
  recordMeasurementRead(element, api, known, roundedMeasurement(value));
  if (!Number.isFinite(value)) noteNonFiniteLayoutAnswer(element, api);
  return value;
}
// A box without layout (display: none) has no client rects. A non-atomic inline box can
// wrap across lines, and the box tree keeps only its bounding rectangle, so its per-line
// rects are unknown.
function measuredClientRects(element) {
  const found = rectangleLookup(element, 'getClientRects');
  if (found.box?.hidden) {
    recordMeasurementRead(element, 'getClientRects', found, undefined);
    return [];
  }
  if (found.box?.inline) {
    recordMeasurementRead(element, 'getClientRects', { ...found, box: null });
    noteNonFiniteLayoutAnswer(element, 'getClientRects');
    return [unknownRect()];
  }
  return [measuredRectFrom(element, 'getClientRects', found)];
}
// One synchronous exchange per replay. Only the host worker owns the pipe.
// Ordinary measurements and final output never use this frame.
let resizeCallbackBox;
function setResizeCallbackBox(measure) {
  resizeCallbackBox = measure;
}
let resizeDelivered = false;
const liveResizeEnabled = process.argv.includes('--resize-measurement');
function requestLayoutSnapshot(serialized, delivery) {
  const lengthInBytes = Buffer.byteLength(serialized);
  const reject = () => {
    if (delivery) delivery.pendingReason = 'delivery-byte-limit';
    return null;
  };
  if (lengthInBytes > snapshotDecodedLimit) return reject();
  let bytes = Buffer.from(serialized);
  if (lengthInBytes > snapshotFrameLimit) {
    // A leading NUL cannot begin a JSON object. Include it in the wire cap.
    try {
      const payload = deflateSync(bytes, { level: 1, maxOutputLength: snapshotFrameLimit - 1 });
      bytes = Buffer.concat([Buffer.from([0]), payload]);
    } catch {
      return reject();
    }
  }
  if (delivery) {
    deliverySnapshot = {
      elements: window.document.getElementsByTagName('*').length,
      decodedBytes: lengthInBytes,
      wireBytes: bytes.length,
    };
  }
  const frame = Buffer.allocUnsafe(bytes.length + 4);
  frame.writeUInt32BE(bytes.length);
  bytes.copy(frame, 4);
  for (let offset = 0; offset < frame.length;) {
    const n = writeSync(1, frame, offset, frame.length - offset);
    if (!n) return null;
    offset += n;
  }
  function receive(length) {
    const buffer = Buffer.allocUnsafe(length);
    for (let offset = 0; offset < length;) {
      const n = readSync(0, buffer, offset, length - offset, null);
      if (!n) throw new Error('Layout measurement unavailable');
      offset += n;
    }
    return buffer;
  }
  const length = receive(4).readUInt32BE();
  return length && length <= 262144 ? JSON.parse(receive(length).toString()) : null;
}

// A Range covers fragments of text or nodes, not its container's border box.
// Use the same unknown rectangle sentinel as a wrapping inline element. Only
// a detached tree proves the absence of fragments without text layout.
const rangeAncestor = Object.getOwnPropertyDescriptor(window.Range.prototype, 'commonAncestorContainer').get;
function rangeGeometry(range, list) {
  const node = rangeAncestor.call(range);
  const element = node.nodeType === 1 ? node : node.parentElement ?? node;
  const api = list ? 'Range.getClientRects' : 'Range.getBoundingClientRect';
  const detached = !nodeConnected.call(node) && nodeDocument.call(node) === window.document &&
    !(nodeRoot.call(node) instanceof window.ShadowRoot);
  const found = { key: xpath(element), box: detached ? { hidden: true } : null };
  const rect = detached ? rectObject(0, 0, 0, 0) : unknownRect();
  recordMeasurementRead(element, api, found, detached && !list ? rectMeasurementAnswer(rect) : undefined);
  if (!detached) noteNonFiniteLayoutAnswer(element, api);
  if (!list) return rect;
  const rects = detached ? [] : [rect];
  Object.defineProperty(rects, 'item', {
    value(index) { return this[index >>> 0] ?? null; },
  });
  return rects;
}

function installMeasuredGeometry() {
  Object.defineProperties(window.Range.prototype, {
    getBoundingClientRect: {
      configurable: true, writable: true,
      value() { return rangeGeometry(this, false); },
    },
    getClientRects: {
      configurable: true, writable: true,
      value() { return rangeGeometry(this, true); },
    },
  });
  const prototypes = [
    window.Element?.prototype,
    window.HTMLElement?.prototype,
    window.SVGElement?.prototype,
  ].filter((prototype, index, all) => prototype && all.indexOf(prototype) === index);
  if (!prototypes.length) return;
  for (const prototype of prototypes) {
    Object.defineProperty(prototype, 'getBoundingClientRect', {
      configurable: true,
      writable: true,
      value() { return measuredRect(this, 'getBoundingClientRect'); },
    });
    Object.defineProperty(prototype, 'getClientRects', {
      configurable: true,
      writable: true,
      value() { return measuredClientRects(this); },
    });
  }
  const numberProperties = [
    'clientWidth', 'clientHeight', 'clientLeft', 'clientTop',
    'offsetWidth', 'offsetHeight', 'offsetLeft', 'offsetTop',
    'scrollWidth', 'scrollHeight',
  ];
  for (const prototype of prototypes) {
    for (const name of numberProperties) {
      Object.defineProperty(prototype, name, {
        configurable: true,
        get() { return measuredNumber(this, name); },
      });
    }
  }
}
function installResizeObserver() {
  let registration = 0;
  const queued = new Set();
  let requested = false;
  let batch;
  let deliveredFromBatch = false;
  // A replay can exhaust its six rectangle layouts just before an observer
  // checkpoint. Share the single observer request, never an observation. The
  // prior registrations only schedule geometry for paths that may be needed.
  const previousDelivery = new Map(layoutMeasurements.lookups
    .filter(row => row?.deliveryTime && row.registration)
    .map(row => [row.registration, row.xpath]));
  let saved;
  function connectedTargets(doc) {
    const targets = new Map();
    for (const entry of queued) {
      if (entry.element.isConnected && entry.element.ownerDocument === doc)
        targets.set(entry, xpath(entry.element));
    }
    return targets;
  }
  function requestDelivery(snapshot, paths, digest) {
    const elements = window.document.getElementsByTagName('*');
    const positions = new WeakMap();
    for (let i = 0; i < elements.length; i++) positions.set(elements[i], i);
    // Reserve the frame even on a failed exchange. Retain no DOM references.
    saved = { digest, positions, tickets: new WeakSet(queued), cancelled: new WeakSet(), registration };
    saved.boxes = requestLayoutSnapshot(JSON.stringify({ targets: [...paths], ...snapshot }), saved);
  }
  function sameElement(node) {
    // A byte-identical replacement or a swap of identical siblings must not
    // inherit geometry merely because the serialized document still matches.
    const index = saved.positions.get(node);
    return index !== undefined && window.document.getElementsByTagName('*')[index] === node;
  }
  const delivered = (node, key, digest) =>
    saved?.digest === digest && sameElement(node) ? saved.boxes?.[key] : null;
  const canRequestDelivery = () => !requested && !saved && previousDelivery.size && queued.size && queued.size <= 256;
  const requestedDelivery = (node, key, snapshot, digest, client = false) => {
    if (client && !requested && !saved && queued.size === 1) {
      const [ticket] = queued;
      if (ticket.element === node && layoutMeasurements.lookups.some(row =>
          row?.registration === ticket.id && row.xpath === key)) {
        requestDelivery(snapshot, new Set([key]), digest);
      }
    }
    if (!client && canRequestDelivery()) {
      const targets = connectedTargets(window.document);
      if (!targets.size || targets.size !== queued.size) return null;
      for (const [entry, path] of targets) {
        if (previousDelivery.get(entry.id) !== path) return null;
      }
      const paths = new Set(targets.values());
      for (const [id, path] of previousDelivery) {
        if (id > registration) paths.add(path);
      }
      if (paths.size > 256) return null;
      requestDelivery(snapshot, paths, digest);
    }
    return delivered(node, key, digest);
  };
  bindResizeDelivery({
    deliveryPossible: () => saved != null || canRequestDelivery(),
    deliveryRectangle: requestedDelivery,
    deliveredRectangle: delivered,
  });
  function invalidateBatch() {
    batch?.observer.disconnect();
    batch = undefined;
  }
  // The layout belongs to this document at this checkpoint. Even a change
  // outside the observed subtree can change a track, selector or containing block.
  function currentBox(node, key) {
    if (!batch || batch.observer.takeRecords().length || batch.revision !== scrollStyleRevision ||
        batch.url !== window.location.href || hasElementScroll || viewportScroll.x || viewportScroll.y) {
      invalidateBatch();
      return null;
    }
    return batch.elements.has(node) && node.isConnected ? batch.boxes?.[key] : null;
  }
  // Admission failures belong to the registrations at this checkpoint.
  // A later observer or a replacement ticket cannot inherit that diagnosis.
  let rejected;
  function deliverySize(ticket, found) {
    const doc = window.document;
    if (!ticket.element.isConnected || ticket.element.ownerDocument !== doc ||
        hasElementScroll || viewportScroll.x || viewportScroll.y || capturingReadTime) return null;
    if (!requested) {
      requested = true;
      const reason = queued.size > 256 ? 'delivery-registration-limit' : snapshotLimit(doc);
      if (reason) {
        rejected = { reason, through: registration };
        found.pendingReason = reason;
        return null;
      }
      const targets = connectedTargets(doc);
      const observer = new window.MutationObserver(invalidateBatch);
      observer.observe(doc, { subtree: true, childList: true, attributes: true, characterData: true });
      batch = {
        targets, observer, revision: scrollStyleRevision, url: window.location.href,
        elements: new WeakSet(doc.getElementsByTagName('*')),
      };
      try {
        setCapturingReadTime(true);
        const snapshot = liveDocumentSnapshot(doc);
        if (snapshot.settledUrl !== batch.url) return null;
        if (saved) {
          // Revalidate at the real checkpoint, after all synchronous writes.
          // A later registration must independently match its planned path.
          const digest = createHash('sha256').update(rectangleBytes(snapshot)).digest('hex');
          if (saved.digest === digest) {
            for (const [entry, path] of targets) {
              const planned = entry.id > saved.registration && !saved.cancelled.has(entry.element) &&
                previousDelivery.get(entry.id) === path;
              if ((!saved.tickets.has(entry) && !planned) || !sameElement(entry.element))
                targets.delete(entry);
            }
            batch.boxes = saved.boxes;
            batch.pendingReason = saved.pendingReason;
          }
        } else if (movedIntersections.size) {
          requestDelivery(snapshot, new Set(targets.values()), createHash('sha256').update(rectangleBytes(snapshot)).digest('hex'));
          batch.boxes = saved.boxes;
          batch.pendingReason = saved.pendingReason;
        } else {
          batch.boxes = requestLayoutSnapshot(JSON.stringify({ targets: [...new Set(targets.values())], ...snapshot }), batch);
        }
      } catch {
        invalidateBatch();
      } finally {
        setCapturingReadTime(false);
      }
    }
    if (rejected && ticket.id <= rejected.through) found.pendingReason = rejected.reason;
    const path = batch?.targets.get(ticket);
    if (!path || path !== xpath(ticket.element)) return null;
    const box = currentBox(ticket.element, path);
    if (batch?.pendingReason) found.pendingReason = batch.pendingReason;
    return box?.resize;
  }
  class LayoutResizeObserver {
    #observed = new Map();
    #pending = new Set();
    constructor(callback) {
      this.callback = callback;
    }
    observe(element) {
      if (!element || this.#observed.has(element)) return;
      const ticket = { element, id: ++registration };
      this.#observed.set(element, ticket);
      queued.add(ticket);
      this.#pending.add(ticket);
      if (this.#pending.size === 1) {
        const pending = this.#pending;
        queueMicrotask(() => this.#deliver(pending));
      }
    }
    unobserve(element) {
      const ticket = this.#observed.get(element);
      if (!ticket) return;
      saved?.cancelled.add(element);
      queued.delete(ticket);
      if (this.#pending.delete(ticket) && !this.#pending.size) this.#pending = new Set();
      this.#observed.delete(element);
    }
    disconnect() {
      for (const ticket of this.#observed.values()) {
        saved?.cancelled.add(ticket.element);
        queued.delete(ticket);
      }
      this.#observed.clear();
      this.#pending = new Set();
    }
    takeRecords() { return []; }
    #deliver(pending) {
      if (pending !== this.#pending || !pending.size) return;
      // Gather entries before invoking the observer. A callback may write
      // layout or cancel registrations, but cannot change its own entry list.
      this.#pending = new Set();
      const entries = [];
      try {
        // A changed suffix must not mix settled and live sizes in one list.
        const lookups = [];
        let replayDelivery = false;
        for (const ticket of pending) {
          if (layoutMeasurements.lookups[priorLookupIndex]?.deliveryTime) replayDelivery = true;
          const found = measurementBoxFor(ticket.element, true, undefined, ticket.id);
          lookups.push({ ticket, found });
        }
        // A moved target can lose its final box because of the callback
        // itself. Measure the whole delivery at its own checkpoint so that
        // the callback does not disappear on alternating replays.
        const live = liveResizeEnabled && (requested || !boxLookupsAligned || replayDelivery ||
          lookups.some(({ found }) => found.box?.scrollFlow || movedMetrics.has(found.key)));
        for (const { ticket, found } of lookups) {
          const entry = this.#measure(ticket, found, live);
          if (entry) entries.push(entry);
        }
        if (!entries.length) return;
        resizeDelivered = true;
        if (live) {
          deliveredFromBatch = true;
          setResizeCallbackBox(currentBox);
        }
        try {
          this.callback(entries, this);
        } catch (error) {
          errors.push(serializeError(error, { type: 'resize-observer-error' }));
        }
      } finally {
        setResizeCallbackBox(undefined);
        for (const ticket of pending) queued.delete(ticket);
        if (!queued.size) invalidateBatch();
      }
    }
    #measure(ticket, found, live) {
      const { element } = ticket;
      if (live) {
        const resize = deliverySize(ticket, found);
        found.deliveryTime = true;
        // The settled tree cannot explain a lost delivery checkpoint. A
        // subsequent ticket may have been replaced or its snapshot discarded.
        if (!resize && deliveredFromBatch && (!batch || !batch.targets.has(ticket)))
          found.pendingReason = 'delivery-invalidated';
        if (resize && boxLookups[found.lookupIndex]) boxLookups[found.lookupIndex].deliveryTime = true;
        found.box = resize ? { resize } : null;
      }
      // ResizeObserver (§3.4): the content rect's origin is the padding offset, its size
      // the content box; inline boxes report zero sizes. An unproven size
      // cannot produce an observation. A later feedback round can deliver it.
      const resize = found.box?.resize;
      const known = resize && ['contentWidth', 'contentHeight', 'paddingLeft', 'paddingTop', 'borderWidth', 'borderHeight']
        .every((key) => Number.isFinite(resize[key]));
      if (!known) {
        notePendingResize();
        recordMeasurementRead(element, 'ResizeObserver', { ...found, box: null });
        return;
      }
      const contentRect = rectObject(resize.paddingLeft, resize.paddingTop, resize.contentWidth, resize.contentHeight);
      recordMeasurementRead(element, 'ResizeObserver', found, rectMeasurementAnswer(contentRect));
      const borderBoxSize = [{ inlineSize: resize.borderWidth, blockSize: resize.borderHeight }];
      const contentBoxSize = [{ inlineSize: contentRect.width, blockSize: contentRect.height }];
      const devicePixelContentBoxSize = [{
        inlineSize: Math.round(contentRect.width * (window.devicePixelRatio || 1)),
        blockSize: Math.round(contentRect.height * (window.devicePixelRatio || 1)),
      }];
      return { target: element, contentRect, borderBoxSize, contentBoxSize, devicePixelContentBoxSize };
    }
  }
  define('ResizeObserver', LayoutResizeObserver);
}
installMeasuredGeometry();
installResizeObserver();

// HTML Standard §3.2.7. The DOM engine does not implement innerText or
// outerText at all; without these definitions an assignment only creates an
// expando and the runtime silently mis-executes the document. The setter
// steps are implementable exactly because they depend on DOM state alone.
// The getter steps depend on rendering, so they are answered only where the
// available facts prove the outcome; anything else is an unresolved layout
// read, never a textContent stand-in.
const textNodeReplaceData = window.CharacterData.prototype.replaceData;
const nodeRemoveChild = window.Node.prototype.removeChild;
const nodeReplaceChild = window.Node.prototype.replaceChild;
const nodeFirstChild = Object.getOwnPropertyDescriptor(window.Node.prototype, 'firstChild').get;
const nodeNextSibling = Object.getOwnPropertyDescriptor(window.Node.prototype, 'nextSibling').get;
const nodePreviousSibling = Object.getOwnPropertyDescriptor(window.Node.prototype, 'previousSibling').get;
const nodeParent = Object.getOwnPropertyDescriptor(window.Node.prototype, 'parentNode').get;
const nodeTextContent = Object.getOwnPropertyDescriptor(window.Node.prototype, 'textContent').get;
const elementReplaceChildren = window.Element.prototype.replaceChildren;
const documentCreateTextNode = window.Document.prototype.createTextNode;
const documentCreateElementNS = window.Document.prototype.createElementNS;
const documentCreateDocumentFragment = window.Document.prototype.createDocumentFragment;
const HTML_NAMESPACE = 'http://www.w3.org/1999/xhtml';
// [LegacyNullToEmptyString] DOMString conversion: null becomes the empty
// string, symbols are a TypeError, everything else goes through String().
function legacyNullToEmptyString(value) {
  if (value === null) return '';
  if (typeof value === 'symbol') throw new window.TypeError('Cannot convert a Symbol value to a string');
  return String(value);
}
// The rendered text fragment for input given document, HTML Standard §3.2.7.
// Every U+000A LF, U+000D CR and CRLF pair produces exactly one br element;
// empty text runs never produce nodes.
function renderedTextFragment(input, document) {
  const fragment = documentCreateDocumentFragment.call(document);
  let position = 0;
  while (position < input.length) {
    let end = position;
    while (end < input.length && input[end] !== '\n' && input[end] !== '\r') end += 1;
    const text = input.slice(position, end);
    position = end;
    if (text !== '') fragment.appendChild(documentCreateTextNode.call(document, text));
    while (position < input.length && (input[position] === '\n' || input[position] === '\r')) {
      if (input[position] === '\r' && input[position + 1] === '\n') position += 1;
      position += 1;
      fragment.appendChild(documentCreateElementNS.call(document, HTML_NAMESPACE, 'br'));
    }
  }
  return fragment;
}
// Merge with the next text node, HTML Standard §3.2.7: append the next
// sibling's data at the end of node, then remove the next sibling.
function mergeWithNextTextNode(node) {
  const next = nodeNextSibling.call(node);
  if (!(next instanceof window.Text)) return;
  textNodeReplaceData.call(node, node.data.length, 0, next.data);
  nodeRemoveChild.call(nodeParent.call(next), next);
}
function requireHTMLElement(receiver) {
  if (!(receiver instanceof window.HTMLElement)) {
    throw new window.TypeError("Illegal invocation");
  }
  return receiver;
}
// The innerText and outerText getter steps are the "get the text" steps.
// Step 1 answers the descendant text content when the element is not being
// rendered. Disconnection is a synchronous DOM proof of that; a layout
// feedback box marked hidden is the only other proof available here. The
// rendered alternative needs computed white-space, text-transform, display
// and visibility facts for every descendant, none of which this runtime can
// prove, so a rendered element's text stays an unresolved layout read.
function elementTextGetterSteps(receiver, api) {
  const element = requireHTMLElement(receiver);
  if (!nodeFirstChild.call(element)) return '';
  if (!nodeConnected.call(element)) return nodeTextContent.call(element);
  const found = measurementBoxFor(element, false, api);
  if (found.box?.hidden) {
    recordMeasurementRead(element, api, found, undefined);
    return nodeTextContent.call(element);
  }
  recordMeasurementRead(element, api, {
    ...found,
    box: null,
    pendingReason: 'rendered-text-unproven',
  }, undefined);
  noteNonFiniteLayoutAnswer(element, api);
  return '';
}
// Set the inner text steps: replace all children with the rendered text
// fragment for the value.
function elementInnerTextSetterSteps(receiver, value) {
  const element = requireHTMLElement(receiver);
  const fragment = renderedTextFragment(legacyNullToEmptyString(value), nodeDocument.call(element));
  elementReplaceChildren.call(element, fragment);
}
function elementOuterTextSetterSteps(receiver, value) {
  const element = requireHTMLElement(receiver);
  const parent = nodeParent.call(element);
  if (parent === null) {
    throw new window.DOMException('outerText setter requires the element to have a parent', 'NoModificationAllowedError');
  }
  const next = nodeNextSibling.call(element);
  const previous = nodePreviousSibling.call(element);
  const fragment = renderedTextFragment(legacyNullToEmptyString(value), nodeDocument.call(element));
  if (!nodeFirstChild.call(fragment)) {
    fragment.appendChild(documentCreateTextNode.call(nodeDocument.call(element), ''));
  }
  nodeReplaceChild.call(parent, fragment, element);
  if (next !== null) {
    const before = nodePreviousSibling.call(next);
    if (before instanceof window.Text) mergeWithNextTextNode(before);
  }
  if (previous instanceof window.Text) mergeWithNextTextNode(previous);
}
function installInnerOuterText() {
  for (const api of ['innerText', 'outerText']) {
    const setter = api === 'innerText' ? elementInnerTextSetterSteps : elementOuterTextSetterSteps;
    Object.defineProperty(window.HTMLElement.prototype, api, {
      configurable: true,
      enumerable: true,
      get() {
        ceReactionsPreSteps();
        try {
          return elementTextGetterSteps(this, api);
        } finally {
          ceReactionsPostSteps();
        }
      },
      set(value) {
        ceReactionsPreSteps();
        try {
          setter(this, value);
        } finally {
          ceReactionsPostSteps();
        }
      },
    });
  }
}
installInnerOuterText();

function intersectionRectFor(element, api) {
  let found = measurementBoxFor(element);
  const lookup = boxLookups[found.lookupIndex];
  // An earlier resize callback may invalidate the settled box even
  // before the first intersection notification could be delivered.
  if (lookup && api === 'IntersectionObserver' && resizeDelivered) lookup.afterResize = true;
  if (liveResizeEnabled && api === 'IntersectionObserver' && movedIntersections.has(found.key) &&
      !found.disconnected && !found.deliveryTime && !found.flowRead) {
    // A moved observer must not borrow a settled sibling's coordinates.
    // A fixed or sticky ancestor can break the document-to-viewport offset.
    const current = currentRectangle(element, found.key, 'intersection');
    let box = (viewportScroll.x || viewportScroll.y) && current?.viewportAnchored ? null : current;
    // Never promote a clock-origin sample into the shared rectangle cache.
    if (box?.initialVisual && state.virtualClock === true && virtualNow === 0 &&
        box.initialVisual.length === 4 && box.initialVisual.every(Number.isFinite)) {
      const [visualX, visualY, visualWidth, visualHeight] = box.initialVisual;
      box = { ...box, visualStatus: 'known', visualRectRequired: true,
        visualX, visualY, visualWidth, visualHeight };
    }
    found = { ...found, box, readTime: box ? true : undefined };
    if (lookup) lookup.metricAtRead = [api, null];
  }
  if (found.box?.hidden) {
    // A proven display:none subtree has no layout box, so it cannot intersect any root.
    // Keep the read proven instead of conflating it with an unknown layout box.
    const rect = rectObject(0, 0, 0, 0);
    rect.displayNone = true;
    recordMeasurementRead(element, api, found, rectMeasurementAnswer(rect));
    return rect;
  }
  const useVisual = found.box && (transformNeedsVisualRect(element) || found.box.visualRectRequired === true);
  const offset = elementScrollOffset(element);
  const box = !offset || (useVisual && found.box.visualStatus === 'unresolved') ? null : found.box;
  if (!box) {
    recordMeasurementRead(element, api, { ...found, box });
    return null;
  }
  const visual = useVisual && box.visualStatus !== 'unresolved';
  const rect = rectObject(
    (visual ? (box.visualX ?? box.x) : box.x) - viewportScroll.x - offset.x,
    (visual ? (box.visualY ?? box.y) : box.y) - viewportScroll.y - offset.y,
    visual ? (box.visualWidth ?? box.width) : box.width,
    visual ? (box.visualHeight ?? box.height) : box.height,
  );
  // The intersection callback itself can also move or replace a target.
  if (lookup && api === 'IntersectionObserver') lookup.intersection = true;
  const answer = rectMeasurementAnswer(rect);
  if (lookup && found.readTime) lookup.metricAtRead = [api, answer];
  recordMeasurementRead(element, api, { ...found, box }, answer);
  return rect;
}
function parseIntersectionMargin(text, rootRect) {
  const raw = String(text ?? '0px').trim() || '0px';
  const parts = raw.split(/\s+/);
  if (parts.length < 1 || parts.length > 4) return null;
  const values = [];
  for (const part of parts) {
    const match = /^(-?(?:[0-9]+(?:\.[0-9]+)?|\.[0-9]+))(px|%)$/.exec(part);
    if (!match) return null;
    values.push({ value: Number(match[1]), unit: match[2] });
  }
  const expanded = [
    values[0],
    values[1] ?? values[0],
    values[2] ?? values[0],
    values[3] ?? values[1] ?? values[0],
  ];
  const resolved = expanded.map((entry, index) => {
    if (entry.unit === 'px') return entry.value;
    const basis = index % 2 === 0 ? rootRect.height : rootRect.width;
    return (entry.value / 100) * basis;
  });
  return { top: resolved[0], right: resolved[1], bottom: resolved[2], left: resolved[3] };
}
function rectangleIntersection(target, root) {
  const left = Math.max(target.left, root.left);
  const top = Math.max(target.top, root.top);
  const right = Math.min(target.right, root.right);
  const bottom = Math.min(target.bottom, root.bottom);
  const widthValue = right - left;
  const heightValue = bottom - top;
  if (widthValue < 0 || heightValue < 0) return rectObject(0, 0, 0, 0);
  return rectObject(left, top, Math.max(0, widthValue), Math.max(0, heightValue));
}
function computeIntersection(element, root, rootMargin, api) {
  const targetRect = intersectionRectFor(element, api);
  if (!targetRect) return { status: 'unknown', reason: 'target' };
  let rootRect;
  if (root && root.nodeType === 1 && root !== window.document.documentElement) {
    rootRect = intersectionRectFor(root, `${api}:root`);
  } else {
    rootRect = rectObject(0, 0, width, height);
  }
  if (!rootRect) return { status: 'unknown', reason: 'root' };
  const margin = parseIntersectionMargin(rootMargin, rootRect);
  if (!margin) return { status: 'unknown', reason: 'margin' };
  const expandedRoot = rectObject(
    rootRect.x - margin.left,
    rootRect.y - margin.top,
    rootRect.width + margin.left + margin.right,
    rootRect.height + margin.top + margin.bottom,
  );
  if (targetRect.displayNone) {
    return {
      status: 'not-intersecting',
      targetRect,
      rootRect: expandedRoot,
      intersectionRect: rectObject(0, 0, 0, 0),
      intersectionRatio: 0,
      isIntersecting: false,
    };
  }
  const intersectionRect = rectangleIntersection(targetRect, expandedRoot);
  const targetArea = targetRect.width * targetRect.height;
  const intersectionArea = intersectionRect.width * intersectionRect.height;
  const edgeIntersecting = intersectionRect.width >= 0 && intersectionRect.height >= 0
    && targetRect.left <= expandedRoot.right && targetRect.right >= expandedRoot.left
    && targetRect.top <= expandedRoot.bottom && targetRect.bottom >= expandedRoot.top;
  const intersectionRatio = targetArea > 0 ? Math.min(1, intersectionArea / targetArea) : (edgeIntersecting ? 1 : 0);
  return {
    status: edgeIntersecting ? 'intersecting' : 'not-intersecting',
    targetRect,
    rootRect: expandedRoot,
    intersectionRect,
    intersectionRatio,
    isIntersecting: edgeIntersecting,
  };
}
// A scroll sweep can revisit one target many times. Count by DOM identity,
// including across registrations and past the diagnostic row limit. Weak
// membership never holds a removed target alive or publishes its identity.
const knownIntersections = new WeakSet();
const unknownIntersections = new WeakSet();
const intersectionCounts = { callbacks: 0, deliveredEntries: 0, checks: 0, targets: 0, unknownChecks: 0, unknownTargets: 0, mixedTargets: 0 };
const unknownByReason = { target: 0, root: 0, margin: 0 };

function recordIntersectionCheck(element, result) {
  intersectionCounts.checks++;
  const unknown = result.status === 'unknown';
  if (unknown) {
    intersectionCounts.unknownChecks++;
    unknownByReason[result.reason]++;
  }
  const current = unknown ? unknownIntersections : knownIntersections;
  if (current.has(element)) return;
  current.add(element);
  if (unknown) intersectionCounts.unknownTargets++;
  if ((unknown ? knownIntersections : unknownIntersections).has(element)) intersectionCounts.mixedTargets++;
  else intersectionCounts.targets++;
}

function intersectionEvidence() {
  if (!intersectionCounts.checks) return undefined;
  const evidence = { ...intersectionCounts, unknownByReason: { ...unknownByReason } };
  if (liveIntersections.snapshots || liveIntersections.shared || liveIntersections.attemptLimit) evidence.liveLayout = { ...liveIntersections };
  return evidence;
}

const intersectionObservers = new Set();
function deliverIntersections(pending) {
  clearSweepLayout();
  const previous = checkingSweep;
  setCheckingSweep(true);
  try {
    for (const [observer, registrations] of pending) observer.deliver(registrations);
  } finally {
    clearSweepLayout();
    setCheckingSweep(previous);
  }
}
class LayoutIntersectionObserver {
  #pending = new Map();
  constructor(callback, options = {}) {
    this.callback = callback;
    this.root = options?.root ?? null;
    this.rootMargin = options?.rootMargin ?? '0px';
    const input = options?.threshold;
    const thresholds = (Array.isArray(input) ? input : [input === undefined ? 0 : input]).map(Number);
    if (thresholds.some(value => !Number.isFinite(value))) throw new TypeError('Invalid intersection threshold');
    if (thresholds.some(value => value < 0 || value > 1)) throw new RangeError('Intersection threshold outside [0, 1]');
    if (!thresholds.length) thresholds.push(0);
    this.thresholds = Object.freeze(thresholds.sort((a, b) => a - b));
    this.observed = new Map();
    // The viewport sweep also drives scroll listeners when there are no
    // active targets. Keep the observer enrolled until explicit disconnect.
    intersectionObservers.add(this);
  }
  observe(element) {
    if (!element || this.observed.has(element)) return;
    // A registration owns its pending delivery and threshold history.
    // Reobserving the same element cannot reactivate a cancelled callback.
    const ticket = {};
    this.observed.set(element, ticket);
    intersectionObservers.add(this);
    const pending = this.#pending;
    pending.set(element, ticket);
    if (pending.size === 1) {
      queueMicrotask(() => {
        if (pending !== this.#pending) return;
        this.#pending = new Map();
        deliverIntersections([[this, pending]]);
      });
    }
  }
  unobserve(element) {
    this.observed.delete(element);
    if (this.#pending.delete(element) && !this.#pending.size) this.#pending = new Map();
  }
  disconnect() {
    this.observed.clear();
    this.#pending = new Map();
    intersectionObservers.delete(this);
  }
  takeRecords() { return []; }
  deliver(registrations) {
    // Capture a single ordered list before the callback can change the DOM.
    // Each subsequent observer or nested scroll gets a fresh layout decision.
    const entries = [];
    for (const [element, ticket] of registrations) {
      const entry = this.#check(element, ticket);
      if (entry) entries.push(entry);
    }
    if (!entries.length) return;
    // Even writes invisible to mutation records (such as a control value)
    // can change another observer's layout. Never share across app code.
    clearSweepLayout();
    const previous = checkingSweep;
    setCheckingSweep(false);
    try {
      intersectionCounts.callbacks++;
      intersectionCounts.deliveredEntries += entries.length;
      this.callback(entries, this);
    } catch (error) {
      errors.push(serializeError(error, { type: 'intersection-observer-error' }));
    } finally {
      setCheckingSweep(previous);
    }
  }
  #check(element, ticket) {
    if (this.observed.get(element) !== ticket) return;
    const result = computeIntersection(element, this.root, this.rootMargin, 'IntersectionObserver');
    recordIntersectionCheck(element, result);
    if (result.status === 'unknown') return;
    const isIntersecting = result.isIntersecting;
    // The first threshold strictly above the ratio identifies its interval.
    // Keep edge contact separate, even when the intersection has zero area.
    let low = 0;
    let high = this.thresholds.length;
    while (low < high) {
      const mid = Math.floor((low + high) / 2);
      if (this.thresholds[mid] <= result.intersectionRatio) low = mid + 1;
      else high = mid;
    }
    if (ticket.thresholdIndex === low && ticket.isIntersecting === isIntersecting) return;
    ticket.thresholdIndex = low;
    ticket.isIntersecting = isIntersecting;
    return {
      time: 0,
      target: element,
      boundingClientRect: result.targetRect,
      rootBounds: result.rootRect,
      intersectionRect: result.intersectionRect,
      intersectionRatio: result.intersectionRatio,
      isIntersecting,
    };
  }
}
function installIntersectionObserver() {
  define('IntersectionObserver', LayoutIntersectionObserver);
}
installIntersectionObserver();
reportAbsentWindowApi('MutationObserver');

const imageStates = new WeakMap();
const trackedImages = new Set();
const imageNetworkLedger = new Set();
function imageEvidenceState(element) {
  return imageStates.get(element) ?? { status: 'pending', intersection: 'unknown', reason: 'not-requested' };
}
function resolvedImageUrl(src) {
  if (!src) return undefined;
  const documentBase = window.document?.baseURI || baseUrl;
  try { return new URL(src, documentBase).href; } catch { return undefined; }
}
// The URL a loaded image was fetched from, resolved against the document base URL (which
// honours `<base href>`) as a browser resolves `src`.
function loadedImageUrl(state) {
  if (state.status !== 'loaded') return undefined;
  return state.currentSrc || resolvedImageUrl(state.src);
}
function imageComplete(state) {
  return (!state.src && !state.srcset) || state.status === 'loaded' || state.status === 'failed';
}
function serializedImageEvidence(element) {
  const state = imageEvidenceState(element);
  return {
    src: state.src,
    url: loadedImageUrl(state),
    ...(assetPrefix ? { assetPrefix, servedPath: state.servedPath } : {}),
    srcset: state.srcset,
    loading: state.loading,
    status: state.status,
    intersection: state.intersection,
    reason: state.reason,
    connected: element.isConnected,
    complete: imageComplete(state),
    currentSrc: state.currentSrc ?? '',
    naturalWidth: state.status === 'loaded' ? state.width : 0,
    naturalHeight: state.status === 'loaded' ? state.height : 0,
    ...(state.status === 'loaded' && state.orientation ? { orientation: state.orientation } : {}),
  };
}
function noteImageNetwork(status, url, extra = {}) {
  const key = `${status}\0${url}\0${extra.source ?? ''}`;
  if (imageNetworkLedger.has(key)) return;
  imageNetworkLedger.add(key);
  network[status].push({ url, type: 'img', ...extra });
}

function asciiWhitespace(character) {
  return character === ' ' || character === '\t' || character === '\n' || character === '\f' || character === '\r';
}
function parseSrcsetAttribute(input) {
  const candidates = [];
  let position = 0;
  const atEnd = () => position >= input.length;
  const current = () => input[position];
  while (true) {
    while (!atEnd() && (asciiWhitespace(current()) || current() === ',')) position += 1;
    if (atEnd()) return candidates;
    let url = '';
    while (!atEnd() && !asciiWhitespace(current())) {
      url += current();
      position += 1;
    }
    const descriptors = [];
    if (url.endsWith(',')) {
      url = url.replace(/,+$/, '');
    } else {
      while (!atEnd() && asciiWhitespace(current())) position += 1;
      let descriptor = '';
      let mode = 'in-descriptor';
      let done = false;
      while (!done) {
        const eof = atEnd();
        const character = eof ? null : current();
        if (mode === 'in-descriptor') {
          if (!eof && asciiWhitespace(character)) {
            if (descriptor) {
              descriptors.push(descriptor);
              descriptor = '';
            }
            mode = 'after-descriptor';
            position += 1;
          } else if (character === ',') {
            position += 1;
            if (descriptor) descriptors.push(descriptor);
            done = true;
          } else if (character === '(') {
            descriptor += character;
            mode = 'in-parens';
            position += 1;
          } else if (eof) {
            if (descriptor) descriptors.push(descriptor);
            done = true;
          } else {
            descriptor += character;
            position += 1;
          }
        } else if (mode === 'in-parens') {
          if (character === ')') {
            descriptor += character;
            mode = 'in-descriptor';
            position += 1;
          } else if (eof) {
            descriptors.push(descriptor);
            done = true;
          } else {
            descriptor += character;
            position += 1;
          }
        } else if (!eof && asciiWhitespace(character)) {
          position += 1;
        } else if (eof) {
          done = true;
        } else {
          mode = 'in-descriptor';
        }
      }
    }
    let error = false;
    let width = null;
    let density = null;
    let futureHeight = null;
    for (const item of descriptors) {
      const widthMatch = /^([0-9]+)w$/.exec(item);
      const densityMatch = /^(-?(?:[0-9]+(?:\.[0-9]+)?|\.[0-9]+)(?:[eE][+-]?[0-9]+)?)x$/.exec(item);
      const heightMatch = /^([0-9]+)h$/.exec(item);
      if (widthMatch) {
        if (width !== null || density !== null) error = true;
        width = Number(widthMatch[1]);
        if (width === 0) error = true;
      } else if (densityMatch) {
        if (width !== null || density !== null || futureHeight !== null) error = true;
        density = Number(densityMatch[1]);
        if (density < 0) error = true;
      } else if (heightMatch) {
        if (futureHeight !== null || density !== null) error = true;
        futureHeight = Number(heightMatch[1]);
        if (futureHeight === 0) error = true;
      } else {
        error = true;
      }
    }
    if (futureHeight !== null && width === null) error = true;
    if (!error) candidates.push({ url, width, density });
  }
}
function splitCssCommaList(input) {
  const parts = [];
  let depth = 0;
  let quote = null;
  let escaped = false;
  let start = 0;
  for (let index = 0; index < input.length; index += 1) {
    const character = input[index];
    if (quote) {
      if (escaped) escaped = false;
      else if (character === '\\') escaped = true;
      else if (character === quote) quote = null;
      continue;
    }
    if (character === '"' || character === "'") {
      quote = character;
    } else if (character === '(') {
      depth += 1;
    } else if (character === ')') {
      depth = Math.max(0, depth - 1);
    } else if (character === ',' && depth === 0) {
      parts.push(input.slice(start, index));
      start = index + 1;
    }
  }
  parts.push(input.slice(start));
  return parts;
}
function finalCssComponent(input) {
  let depth = 0;
  let quote = null;
  let escaped = false;
  let start = null;
  let finalStart = null;
  for (let index = 0; index < input.length; index += 1) {
    const character = input[index];
    if (quote) {
      if (escaped) escaped = false;
      else if (character === '\\') escaped = true;
      else if (character === quote) quote = null;
      continue;
    }
    if (character === '"' || character === "'") {
      quote = character;
    } else if (character === '(') {
      depth += 1;
    } else if (character === ')') {
      depth = Math.max(0, depth - 1);
    }
    if (depth === 0 && asciiWhitespace(character)) {
      start = null;
    } else if (start === null) {
      start = index;
      finalStart = index;
    }
  }
  if (finalStart === null) return null;
  return { value: input.slice(finalStart).trim(), media: input.slice(0, finalStart).trim() };
}
const cssLengthUnits = new Set([
  'px', 'cm', 'mm', 'q', 'in', 'pt', 'pc',
  'cap', 'ch', 'em', 'ex', 'ic', 'lh', 'rem', 'rlh',
  'vw', 'vh', 'vi', 'vb', 'vmin', 'vmax',
  'svw', 'svh', 'svi', 'svb', 'svmin', 'svmax',
  'lvw', 'lvh', 'lvi', 'lvb', 'lvmin', 'lvmax',
  'dvw', 'dvh', 'dvi', 'dvb', 'dvmin', 'dvmax',
  'cqw', 'cqh', 'cqi', 'cqb', 'cqmin', 'cqmax',
]);
function resolveSimpleLength(text) {
  const match = /^([+-]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[eE][+-]?[0-9]+)?)([a-zA-Z]+)?$/.exec(text.trim());
  if (!match) {
    return /^(?:calc|min|max|clamp|round|mod|rem)\([\s\S]*\)$/i.test(text.trim())
      ? { status: 'unknown' }
      : { status: 'invalid' };
  }
  const value = Number(match[1]);
  const unit = (match[2] ?? '').toLowerCase();
  if (!Number.isFinite(value) || value < 0) return { status: 'invalid' };
  if (!unit) return value === 0 ? { status: 'known', value: 0 } : { status: 'invalid' };
  if (!cssLengthUnits.has(unit)) return { status: 'invalid' };
  const absolute = {
    px: 1,
    in: 96,
    cm: 96 / 2.54,
    mm: 96 / 25.4,
    q: 96 / 101.6,
    pt: 96 / 72,
    pc: 16,
  }[unit];
  if (absolute) return { status: 'known', value: value * absolute };
  if (unit === 'vw') return { status: 'known', value: value * width / 100 };
  if (unit === 'vh') return { status: 'known', value: value * height / 100 };
  if (unit === 'vmin') return { status: 'known', value: value * Math.min(width, height) / 100 };
  if (unit === 'vmax') return { status: 'known', value: value * Math.max(width, height) / 100 };
  return { status: 'unknown' };
}
function evaluateSimpleMediaCondition(condition) {
  let text = condition.trim();
  let negate = false;
  const notMatch = /^not\b/i.exec(text);
  if (notMatch) {
    negate = true;
    text = text.slice(notMatch[0].length).trimStart();
  }
  if (/\bor\b/i.test(text)) return null;
  let position = 0;
  let result = true;
  while (position < text.length) {
    const rest = text.slice(position);
    const feature = /^\(\s*((?:min-|max-)?(?:device-)?(?:width|height))\s*:\s*([^()]+?)\s*\)/i.exec(rest);
    if (!feature) return null;
    const length = resolveSimpleLength(feature[2]);
    if (length.status !== 'known') return null;
    const name = feature[1].toLowerCase();
    const actual = name.endsWith('width') ? width : height;
    const expected = length.value;
    const matches = name.startsWith('min-') ? actual >= expected : name.startsWith('max-') ? actual <= expected : actual === expected;
    result &&= matches;
    position += feature[0].length;
    while (position < text.length && asciiWhitespace(text[position])) position += 1;
    if (position >= text.length) break;
    const andMatch = /^and\b/i.exec(text.slice(position));
    if (!andMatch) return null;
    position += andMatch[0].length;
    while (position < text.length && asciiWhitespace(text[position])) position += 1;
  }
  return negate ? !result : result;
}
function parseSizesForImageSource(sizes, element) {
  if (sizes === '') return { status: 'known', value: width };
  const entries = splitCssCommaList(sizes.replace(/\/\*[\s\S]*?\*\//g, ' '));
  for (const [index, rawEntry] of entries.entries()) {
    const entry = rawEntry.trim();
    if (!entry) continue;
    if (/^auto$/i.test(entry)) {
      if (index === 0 && !element.isConnected) continue;
      return { status: 'unknown' };
    }
    const final = finalCssComponent(entry);
    if (!final) continue;
    const length = resolveSimpleLength(final.value);
    if (length.status === 'invalid') continue;
    if (!final.media) return length.status === 'known' ? length : { status: 'unknown' };
    const mediaMatches = evaluateSimpleMediaCondition(final.media);
    if (mediaMatches === null) return { status: 'unknown' };
    if (!mediaMatches) continue;
    return length.status === 'known' ? length : { status: 'unknown' };
  }
  return { status: 'known', value: width };
}
function selectImageSource(element, state) {
  const parent = element.parentElement;
  if (parent?.localName === 'picture') {
    for (const child of parent.children) {
      if (child === element) break;
      if (child.localName === 'source' && child.hasAttribute('srcset')) return { status: 'unknown' };
    }
  }
  const parsed = state.srcset === '' ? [] : parseSrcsetAttribute(state.srcset);
  const candidates = parsed.map((candidate) => ({ ...candidate }));
  const hasDensityOne = candidates.some((candidate) => candidate.density === 1);
  const hasWidthDescriptor = candidates.some((candidate) => candidate.width !== null);
  if (state.src !== '' && !hasDensityOne && !hasWidthDescriptor) candidates.push({ url: state.src, width: null, density: null });
  let sourceSize = null;
  if (hasWidthDescriptor) {
    const parsedSize = parseSizesForImageSource(state.sizes, element);
    if (parsedSize.status !== 'known') return { status: 'unknown' };
    sourceSize = parsedSize.value;
  }
  const normalized = candidates.map((candidate) => ({
    url: candidate.url,
    density: candidate.density ?? (candidate.width === null ? 1 : candidate.width / sourceSize),
  }));
  if (!normalized.length) return { status: 'missing' };
  const unique = [];
  for (const candidate of normalized) {
    if (!unique.some((existing) => existing.density === candidate.density)) unique.push(candidate);
  }
  unique.sort((a, b) => a.density - b.density);
  const devicePixelRatio = Number.isFinite(window.devicePixelRatio) && window.devicePixelRatio > 0 ? window.devicePixelRatio : 1;
  const selected = unique.find((candidate) => candidate.density >= devicePixelRatio) ?? unique[unique.length - 1];
  return { status: 'selected', url: selected.url, density: selected.density };
}
function pngImageDimensions(bytes) {
  if (bytes.length < 24 || bytes[0] !== 0x89 || bytes[1] !== 0x50) return null;
  return { width: bytes.readUInt32BE(16), height: bytes.readUInt32BE(20) };
}
function gifImageDimensions(bytes) {
  if (bytes.length < 10 || bytes.toString('ascii', 0, 3) !== 'GIF') return null;
  return { width: bytes.readUInt16LE(6), height: bytes.readUInt16LE(8) };
}
function jpegImageDimensions(bytes) {
  if (bytes.length < 4 || bytes[0] !== 0xff || bytes[1] !== 0xd8) return null;
  let offset = 2;
  while (offset + 9 < bytes.length) {
    if (bytes[offset] !== 0xff) {
      offset += 1;
      continue;
    }
    const marker = bytes[offset + 1];
    const length = bytes.readUInt16BE(offset + 2);
    if (marker >= 0xc0 && marker <= 0xcf && ![0xc4, 0xc8, 0xcc].includes(marker)) {
      return { width: bytes.readUInt16BE(offset + 7), height: bytes.readUInt16BE(offset + 5) };
    }
    offset += 2 + Math.max(2, length);
  }
  return null;
}
function svgImageDimensions(bytes) {
  const text = bytes.toString('utf8', 0, Math.min(bytes.length, 65536));
  const tag = /<svg\b([^>]*)>/i.exec(text)?.[1];
  if (!tag) return null;
  const attr = (name) => new RegExp(`${name}\\s*=\\s*["']([^"']+)["']`, 'i').exec(tag)?.[1];
  const length = (value) => {
    const match = /^\s*([0-9]+(?:\.[0-9]+)?)\s*(?:px)?\s*$/i.exec(String(value ?? ''));
    return match ? Number(match[1]) : null;
  };
  const width = length(attr('width'));
  const height = length(attr('height'));
  if (width && height) return { width, height };
  const viewBox = attr('viewBox')?.trim().split(/[\s,]+/).map(Number);
  if (viewBox?.length === 4 && viewBox.every(Number.isFinite) && viewBox[2] > 0 && viewBox[3] > 0) {
    return { width: viewBox[2], height: viewBox[3] };
  }
  return null;
}
function webpImageDimensions(bytes) {
  if (bytes.length < 20 || bytes.toString('ascii', 0, 4) !== 'RIFF' || bytes.toString('ascii', 8, 12) !== 'WEBP') return null;
  const end = Math.min(bytes.length, 8 + bytes.readUInt32LE(4));
  let offset = 12;
  let bitstreamDimensions = null;
  while (offset + 8 <= end) {
    const chunk = bytes.toString('ascii', offset, offset + 4);
    const size = bytes.readUInt32LE(offset + 4);
    const payload = offset + 8;
    if (payload + size > end) return null;
    if (chunk === 'VP8X' && size >= 10) {
      const width = (bytes[payload + 4] | (bytes[payload + 5] << 8) | (bytes[payload + 6] << 16)) + 1;
      const height = (bytes[payload + 7] | (bytes[payload + 8] << 8) | (bytes[payload + 9] << 16)) + 1;
      return width > 0 && height > 0 ? { width, height } : null;
    }
    if (!bitstreamDimensions && chunk === 'VP8L' && size >= 5 && bytes[payload] === 0x2f) {
      const bits = bytes.readUInt32LE(payload + 1);
      bitstreamDimensions = { width: (bits & 0x3fff) + 1, height: ((bits >>> 14) & 0x3fff) + 1 };
    }
    if (!bitstreamDimensions && chunk === 'VP8 ' && size >= 10 &&
      bytes[payload + 3] === 0x9d && bytes[payload + 4] === 0x01 && bytes[payload + 5] === 0x2a) {
      bitstreamDimensions = {
        width: bytes.readUInt16LE(payload + 6) & 0x3fff,
        height: bytes.readUInt16LE(payload + 8) & 0x3fff,
      };
    }
    offset = payload + size + (size % 2);
  }
  return bitstreamDimensions && bitstreamDimensions.width > 0 && bitstreamDimensions.height > 0 ? bitstreamDimensions : null;
}
// The orientation in the first directory of an Exif block (Exif 2.3 §4.6.4), 1 when upright.
function exifOrientation(exif) {
  if (exif.length < 8) return 1;
  const little = exif.toString('latin1', 0, 4) === 'II*\0';
  if (!little && exif.toString('latin1', 0, 4) !== 'MM\0*') return 1;
  const short = (at) => little ? exif.readUInt16LE(at) : exif.readUInt16BE(at);
  const long = (at) => little ? exif.readUInt32LE(at) : exif.readUInt32BE(at);
  const directory = long(4);
  if (directory + 2 > exif.length) return 1;
  for (let index = 0; index < short(directory); index += 1) {
    const entry = directory + 2 + index * 12;
    if (entry + 12 > exif.length) return 1;
    if (short(entry) !== 0x0112) continue;
    const value = short(entry + 8);
    return short(entry + 2) === 3 && long(entry + 4) === 1 && value >= 1 && value <= 8 ? value : 1;
  }
  return 1;
}
function jpegOrientation(bytes) {
  let at = 2;
  while (at + 4 <= bytes.length && bytes[at] === 0xff) {
    // A marker may have any number of fill bytes before it.
    if (bytes[at + 1] === 0xff) {
      at += 1;
      continue;
    }
    const end = at + 2 + bytes.readUInt16BE(at + 2);
    if (bytes[at + 1] === 0xda || end > bytes.length) return 1;
    if (bytes[at + 1] === 0xe1 && bytes.toString('latin1', at + 4, at + 10) === 'Exif\0\0') {
      return exifOrientation(bytes.subarray(at + 10, end));
    }
    at = end;
  }
  return 1;
}
// The Exif block of a PNG image is known before its picture data (PNG 3 §11.3.4.5).
function pngOrientation(bytes) {
  let at = 8;
  while (at + 8 <= bytes.length) {
    const end = at + 8 + bytes.readUInt32BE(at);
    const kind = bytes.toString('latin1', at + 4, at + 8);
    if (kind === 'IDAT' || end > bytes.length) return 1;
    if (kind === 'eXIf') return exifOrientation(bytes.subarray(at + 8, end));
    at = end + 4;
  }
  return 1;
}
// The size an image is shown at. Orientations 5 to 8 turn it by a quarter.
function shownDimensions(stored, orientation) {
  if (!stored || orientation === 1) return stored;
  return orientation < 5
    ? { ...stored, orientation }
    : { width: stored.height, height: stored.width, orientation };
}
function imageDimensions(bytes, type) {
  if (!bytes?.length) return null;
  const png = () => shownDimensions(pngImageDimensions(bytes), pngOrientation(bytes));
  const jpeg = () => shownDimensions(jpegImageDimensions(bytes), jpegOrientation(bytes));
  if (type?.includes('png')) return png();
  if (type?.includes('gif')) return gifImageDimensions(bytes);
  if (type?.includes('jpeg') || type?.includes('jpg')) return jpeg();
  if (type?.includes('svg')) return svgImageDimensions(bytes);
  // Chrome ignores the Exif data of a WebP image.
  if (type?.includes('webp')) return webpImageDimensions(bytes);
  return png() ?? gifImageDimensions(bytes) ?? jpeg() ?? svgImageDimensions(bytes) ?? webpImageDimensions(bytes);
}
function imageBytesFromDataUrl(src) {
  if (!src.startsWith('data:image/')) return null;
  const comma = src.indexOf(',');
  if (comma < 0) return null;
  const metadata = src.slice(5, comma);
  const body = src.slice(comma + 1);
  try {
    return {
      bytes: metadata.includes(';base64') ? Buffer.from(body, 'base64') : Buffer.from(decodeURIComponent(body), 'utf8'),
      contentType: metadata.split(';')[0] || 'application/octet-stream',
    };
  } catch {
    return null;
  }
}
function imageEncodingError() {
  try {
    return new window.DOMException('The image could not be decoded.', 'EncodingError');
  } catch {
    const error = new Error('The image could not be decoded.');
    error.name = 'EncodingError';
    return error;
  }
}
function rejectImageDecodeWaiters(state) {
  const waiters = state?.decodeWaiters?.splice(0) ?? [];
  for (const waiter of waiters) {
    scheduleVirtual(() => waiter.reject(imageEncodingError()), 0, [], false);
  }
}
function settleImageDecodeWaiters(state, loaded) {
  const waiters = state.decodeWaiters?.splice(0) ?? [];
  for (const waiter of waiters) {
    scheduleVirtual(() => {
      if (loaded) waiter.resolve();
      else waiter.reject(imageEncodingError());
    }, 0, [], false);
  }
}
function decodeImage() {
  const element = this;
  return new window.Promise((resolve, reject) => {
    queueMicrotask(() => {
      const state = imageStates.get(element);
      if (!state || (!state.src && !state.srcset) || state.status === 'failed') {
        scheduleVirtual(() => reject(imageEncodingError()), 0, [], false);
        return;
      }
      if (state.status === 'loaded') {
        scheduleVirtual(() => resolve(), 0, [], false);
        return;
      }
      state.decodeWaiters.push({ resolve, reject });
    });
  });
}
function settleImage(element, token, outcome) {
  const state = imageStates.get(element);
  if (!state || state.token !== token) return;
  if (outcome.loaded) {
    const density = state.density ?? 1;
    state.status = 'loaded';
    state.servedPath = outcome.servedPath;
    state.width = outcome.dimensions && density > 0 ? Math.floor(outcome.dimensions.width / density) : 0;
    state.height = outcome.dimensions && density > 0 ? Math.floor(outcome.dimensions.height / density) : 0;
    state.orientation = outcome.dimensions?.orientation;
    state.reason = outcome.dimensions && density > 0 ? 'loaded' : 'loaded-dimensions-unknown';
    element.dispatchEvent(new window.Event('load'));
    settleImageDecodeWaiters(state, true);
  } else if (outcome.failed) {
    state.status = 'failed';
    state.reason = outcome.reason ?? 'failed';
    element.dispatchEvent(new window.Event('error'));
    settleImageDecodeWaiters(state, false);
  }
}
function requestImage(element, src, token) {
  const declaredExact = resourceEntry(src);
  const declared = answerDeclaredResource(src);
  const local = resolveLocal(src);
  const data = imageBytesFromDataUrl(src);
  let outcome = null;
  if (declared.failed) {
    noteImageNetwork('failed', src, { source: 'declared' });
    outcome = { failed: true, reason: 'declared-failure' };
  } else if (data) {
    noteImageNetwork('answered', src.slice(0, 128), { source: 'data-url' });
    outcome = { loaded: true, dimensions: imageDimensions(data.bytes, data.contentType) };
  } else if (declared.response) {
    noteImageNetwork('answered', src, { source: 'declared' });
    outcome = { loaded: true, dimensions: null };
  } else if (local) {
    try {
      const bytes = readArtifact(local);
      noteImageNetwork('answered', src, { source: 'local-file', file: local });
      outcome = { loaded: true, dimensions: imageDimensions(bytes, servedContentType(local)),
        servedPath: assetPrefix ? '/' + path.relative(rootReal, local).split(path.sep).join('/') : undefined };
    } catch {
      outcome = { failed: true, reason: 'local-file-unreadable' };
    }
  } else if (declaredExact === 'loaded') {
    noteImageNetwork('answered', src, { source: 'declared' });
    outcome = { loaded: true, dimensions: null };
  } else {
    const absolute = absoluteRequestUrl(src);
    const fact = elementRequestFacts(element, 'img');
    const ineligible = absolute ? ineligibleRemoteRequestReason(fact, absolute) : 'the request URL is invalid';
    const remote = absolute && !ineligible ? remoteResourceEntry(absolute) : undefined;
    if (remote) {
      const decision = imageResponseDecision(remote, absolute, {
        initiator: 'img',
        mode: fact.mode,
        credentialsMode: fact.credentials,
        origin: executedOrigin(),
      });
      if (decision.outcome === 'accepted') {
        noteImageNetwork('answered', absolute, { source: 'remote-resource', sha256: remote.sha256, finalUrl: remote.finalUrl });
        outcome = { loaded: true, dimensions: imageDimensions(decision.bytes, decision.contentType) };
      } else if (decision.outcome === 'refused') {
        noteImageNetwork('failed', absolute, { source: 'remote-resource', reason: decision.reason, sha256: remote.sha256, finalUrl: remote.finalUrl });
        outcome = { failed: true, reason: decision.reason };
      } else {
        noteImageNetwork('pending', absolute, { source: 'remote-resource', ...fact, reason: decision.reason });
        const state = imageStates.get(element);
        if (state?.token === token) state.reason = decision.reason;
        return;
      }
    } else {
      const reason = ineligible ?? (declaredExact === 'unknown' ? 'declared resource availability is unknown' : 'no recorded remote response');
      noteImageNetwork('pending', absolute ?? src, {
        source: declaredExact === 'unknown' ? 'declared-unknown' : 'unavailable',
        ...fact,
        reason,
      });
      const state = imageStates.get(element);
      if (state?.token === token) state.reason = reason;
      return;
    }
  }
  scheduleVirtual(() => settleImage(element, token, outcome), 0, [], false);
}
function startImageRequest(element, state) {
  if (state.requestStarted) return;
  const selection = selectImageSource(element, state);
  if (selection.status === 'unknown') {
    state.reason = 'srcset-selection-unknown';
    return;
  }
  state.requestStarted = true;
  state.lazyWaiting = false;
  if (selection.status === 'missing') {
    state.currentSrc = '';
    scheduleVirtual(() => settleImage(element, state.token, { failed: true, reason: 'no-image-source' }), 0, [], false);
    return;
  }
  state.density = selection.density;
  state.currentSrc = resolvedImageUrl(selection.url) ?? '';
  requestImage(element, selection.url, state.token);
}
function reconsiderLazyImage(element) {
  const state = imageStates.get(element);
  if (!state?.lazyWaiting) return;
  if (!element.isConnected) {
    state.intersection = 'not-intersecting';
    state.reason = 'not-connected';
    return;
  }
  const intersection = computeIntersection(element, null, '0px', 'lazy-image');
  state.intersection = intersection.status;
  if (intersection.status !== 'intersecting') {
    state.reason = intersection.status === 'unknown' ? 'intersection-unknown' : 'outside-viewport';
    return;
  }
  state.reason = 'pending';
  startImageRequest(element, state);
}
function queueImageUpdate(element, state) {
  queueMicrotask(() => {
    const current = imageStates.get(element);
    if (!current || current.token !== state.token) return;
    if (state.lazyWaiting) reconsiderLazyImage(element);
    else startImageRequest(element, state);
  });
}
function imageUpdateInput(element) {
  return {
    src: element.getAttribute('src') ?? '',
    srcset: element.getAttribute('srcset') ?? '',
    sizes: element.getAttribute('sizes') ?? '',
    crossorigin: element.getAttribute('crossorigin') ?? '',
    referrerpolicy: element.getAttribute('referrerpolicy') ?? '',
    loading: (element.getAttribute('loading') ?? '').toLowerCase(),
  };
}
function sameImageUpdateInput(state, input) {
  return state.src === input.src && state.srcset === input.srcset && state.sizes === input.sizes &&
    state.crossorigin === input.crossorigin && state.referrerpolicy === input.referrerpolicy &&
    state.loading === input.loading;
}
function processImage(element) {
  if (!element || element.localName !== 'img') return;
  const input = imageUpdateInput(element);
  const prior = imageStates.get(element);
  if (prior && sameImageUpdateInput(prior, input)) return;
  const token = (prior?.token ?? 0) + 1;
  rejectImageDecodeWaiters(prior);
  const state = {
    token,
    ...input,
    status: 'pending',
    intersection: input.loading === 'lazy' ? 'unknown' : 'not-applicable',
    reason: input.src || input.srcset ? 'pending' : 'no-src',
    width: 0,
    height: 0,
    density: 1,
    currentSrc: '',
    requestStarted: false,
    lazyWaiting: false,
    decodeWaiters: [],
  };
  imageStates.set(element, state);
  trackedImages.add(element);
  if (!input.src && !input.srcset) return;
  if (input.loading === 'lazy') {
    state.lazyWaiting = true;
    state.reason = 'lazy-load-pending';
  }
  queueImageUpdate(element, state);
}
function processInsertedImage(element) {
  const prior = imageStates.get(element);
  if (!prior) {
    processImage(element);
    return;
  }
  if (sameImageUpdateInput(prior, imageUpdateInput(element))) {
    if (prior.lazyWaiting) reconsiderLazyImage(element);
    return;
  }
  processImage(element);
}
function installImages() {
  if (window.HTMLImageElement) {
    for (const [name, pick] of Object.entries({
      complete(element, state) { return imageComplete(state); },
      naturalWidth(element, state) { return state.status === 'loaded' ? state.width : 0; },
      naturalHeight(element, state) { return state.status === 'loaded' ? state.height : 0; },
      currentSrc(element, state) { return state.currentSrc ?? ''; },
    })) {
      Object.defineProperty(window.HTMLImageElement.prototype, name, {
        configurable: true,
        get() { return pick(this, imageEvidenceState(this)); },
      });
    }
    if (!Object.getOwnPropertyDescriptor(window.HTMLImageElement.prototype, 'decode')) {
      Object.defineProperty(window.HTMLImageElement.prototype, 'decode', {
        configurable: true,
        enumerable: true,
        writable: true,
        value: decodeImage,
      });
    }
    try {
      const imagePrototype = window.HTMLImageElement.prototype;
      const patchImageSourceSetter = (name) => {
        const descriptor = Object.getOwnPropertyDescriptor(imagePrototype, name);
        if (!descriptor || typeof descriptor.set !== 'function') return;
        const originalSet = descriptor.set;
        Object.defineProperty(imagePrototype, name, {
          ...descriptor,
          set(value) {
            const attributeName = name === 'crossOrigin' ? 'crossorigin' : name.toLowerCase();
            const before = this.getAttribute(attributeName);
            originalSet.call(this, value);
            if (this.getAttribute(attributeName) !== before) noteStyleInputChange();
            processImage(this);
          },
        });
      };
      for (const name of ['src', 'srcset', 'sizes', 'crossOrigin']) patchImageSourceSetter(name);
      const imageAttributeNames = new Set(['src', 'srcset', 'sizes', 'crossorigin', 'referrerpolicy', 'loading']);
      const patchImageAttributeMethod = (name) => {
        const descriptor = Object.getOwnPropertyDescriptor(window.Element.prototype, name);
        if (!descriptor || typeof descriptor.value !== 'function') return;
        const original = descriptor.value;
        Object.defineProperty(window.Element.prototype, name, {
          ...descriptor,
          value(...args) {
            const attributeName = String(args[0] ?? '').toLowerCase();
            const tracked = this.localName === 'img' && imageAttributeNames.has(attributeName);
            const before = tracked ? this.getAttribute(attributeName) : null;
            const result = original.apply(this, args);
            if (tracked) {
              if (this.getAttribute(attributeName) !== before) noteStyleInputChange();
              processImage(this);
            }
            return result;
          },
        });
      };
      for (const name of ['setAttribute', 'removeAttribute', 'toggleAttribute']) patchImageAttributeMethod(name);
    } catch (error) {
      missingBrowserApis.push(`image write tracking: ${error instanceof Error ? error.message : String(error)}`);
    }
    const imageObserver = new window.MutationObserver((records) => {
      for (const record of records) {
        if (record.type === 'attributes' && record.target?.localName === 'img') processImage(record.target);
        for (const node of record.addedNodes ?? []) {
          if (node?.nodeType !== 1) continue;
          if (node.localName === 'img') processInsertedImage(node);
          if (node.querySelectorAll) for (const image of node.querySelectorAll('img')) processInsertedImage(image);
        }
      }
    });
    imageObserver.observe(window.document, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ['src', 'srcset', 'sizes', 'crossorigin', 'referrerpolicy', 'loading'],
    });
    for (const image of window.document.querySelectorAll('img')) processImage(image);
  }
}
installImages();
const externalResourceStates = new WeakMap();
const externalResourceLedger = new Set();
// A link with the icon keyword is not a document resource (#1484). The HTML Standard gives it
// fetch setup steps but no steps that process the response for the document, so no load or
// error event reaches the element, and the icon is only used for the browser's own interface.
// It never draws in the viewport. The reference engine was checked: headless Chrome may fetch
// icons for its own interface, but no load or error handler at the element runs. Requesting it
// here would run handlers the reference never runs, and an unavailable icon would block a screen
// it cannot change.
function externalResourceSpec(element) {
  if (!element || element.nodeType !== 1) return null;
  if (element.localName === 'image') {
    const href = element.getAttribute('href') ?? element.getAttribute('xlink:href') ?? '';
    return { type: 'svg-image', url: href };
  }
  if (element.localName === 'use') {
    const href = element.getAttribute('href') ?? element.getAttribute('xlink:href') ?? '';
    return { type: 'svg-use', url: href };
  }
  return null;
}
function noteExternalResourceNetwork(status, url, type, extra = {}) {
  const key = `${status}\0${url}\0${type}\0${extra.source ?? ''}`;
  if (externalResourceLedger.has(key)) return;
  externalResourceLedger.add(key);
  network[status].push({ url, type, ...extra });
}
function finishExternalResource(element, token, outcome) {
  const state = externalResourceStates.get(element);
  if (!state || state.token !== token) return;
  if (outcome.loaded) {
    state.status = 'loaded';
    element.dispatchEvent(new window.Event('load'));
  } else if (outcome.failed) {
    state.status = 'failed';
    state.reason = outcome.reason ?? 'failed';
    element.dispatchEvent(new window.Event('error'));
  }
}
function processExternalResource(element) {
  const spec = externalResourceSpec(element);
  if (!spec) return;
  const raw = spec.url.trim();
  const prior = externalResourceStates.get(element);
  if (prior?.url === raw) return;
  const token = (prior?.token ?? 0) + 1;
  externalResourceStates.set(element, { token, url: raw, status: 'pending', reason: raw ? 'pending' : 'no-url' });
  if (!raw || raw.startsWith('#')) return;
  const type = spec.type;
  const fail = (reason, source = 'unavailable') => {
    noteExternalResourceNetwork('failed', raw, type, { source, reason });
    scheduleVirtual(() => finishExternalResource(element, token, { failed: true, reason }), 0, [], false);
  };
  const load = (source, extra = {}) => {
    noteExternalResourceNetwork('answered', raw, type, { source, ...extra });
    scheduleVirtual(() => finishExternalResource(element, token, { loaded: true }), 0, [], false);
  };
  const declaredExact = resourceEntry(raw);
  const declared = answerDeclaredResource(raw);
  if (declared.failed) return fail('declared-failure', 'declared');
  if (declared.response || declaredExact === 'loaded') return load('declared', { provenance: 'mock' });
  if (raw.startsWith('data:image/')) return load('data-url');
  const local = resolveLocal(raw);
  if (local) {
    try {
      const bytes = readArtifact(local);
      const contentType = servedContentType(local);
      if (!imageContentTypeAcceptedForWorker(contentType)) return fail(`local resource is served as ${contentType ?? 'no content type'}, not an image type`, 'local-file');
      return load('local-file', { file: local, bytes: bytes.length });
    } catch {
      return fail('local-file-unreadable', 'local-file');
    }
  }
  const absolute = absoluteRequestUrl(raw);
  const fact = elementRequestFacts(element, type);
  const ineligible = absolute ? ineligibleRemoteRequestReason(fact, absolute) : 'the request URL is invalid';
  if (!absolute || ineligible || !crossOriginUrl(absolute)) {
    noteExternalResourceNetwork('pending', absolute ?? raw, type, {
      source: declaredExact === 'unknown' ? 'declared-unknown' : 'unavailable',
      ...fact,
      reason: ineligible ?? (declaredExact === 'unknown' ? 'declared resource availability is unknown' : 'no recorded remote response'),
    });
    return;
  }
  const remote = remoteResourceEntry(absolute);
  if (!remote) {
    noteExternalResourceNetwork('pending', absolute, type, { source: 'unavailable', ...fact, reason: 'no recorded remote response' });
    return;
  }
  const decision = imageResponseDecision(remote, absolute, {
    initiator: type,
    mode: fact.mode,
    credentialsMode: fact.credentials,
    origin: executedOrigin(),
  });
  if (decision.outcome === 'accepted') {
    noteExternalResourceNetwork('answered', absolute, type, { source: 'remote-resource', sha256: remote.sha256, finalUrl: remote.finalUrl });
    scheduleVirtual(() => finishExternalResource(element, token, { loaded: true }), 0, [], false);
  } else if (decision.outcome === 'refused') {
    noteExternalResourceNetwork('failed', absolute, type, { source: 'remote-resource', reason: decision.reason, sha256: remote.sha256, finalUrl: remote.finalUrl });
    scheduleVirtual(() => finishExternalResource(element, token, { failed: true, reason: decision.reason }), 0, [], false);
  } else {
    noteExternalResourceNetwork('pending', absolute, type, { source: 'remote-resource', ...fact, reason: decision.reason });
  }
}
function imageContentTypeAcceptedForWorker(contentType) {
  return typeof contentType === 'string' && contentType.split(';', 1)[0].trim().toLowerCase().startsWith('image/');
}
function scanExternalResources(rootNode) {
  if (!rootNode) return;
  if (rootNode.nodeType === 1) processExternalResource(rootNode);
  if (rootNode.querySelectorAll) for (const element of rootNode.querySelectorAll('image,use')) processExternalResource(element);
}
function installExternalResources() {
  const externalResourceObserver = new window.MutationObserver((records) => {
    for (const record of records) {
      if (record.type === 'attributes') processExternalResource(record.target);
      for (const node of record.addedNodes ?? []) scanExternalResources(node);
    }
  });
  externalResourceObserver.observe(window.document, {
    childList: true,
    subtree: true,
    attributes: true,
    attributeFilter: ['href', 'xlink:href'],
  });
  scanExternalResources(window.document);
}
installExternalResources();

// SVG and canvas text measurement are deterministic host measurements. They use the
// same public-shape approximation as the model layout measurer, and every use is
// recorded as deterministic rather than presented as browser evidence.
function deterministicTextWidth(text, fontSize = 16, letterSpacing = 0) {
  let widthValue = 0;
  for (const ch of String(text ?? "")) {
    widthValue += /\s/u.test(ch)
      ? fontSize * 0.28
      : ch.codePointAt(0) <= 0xff
        ? fontSize * 0.52
        : fontSize;
    widthValue += letterSpacing;
  }
  return widthValue;
}
function measurementFontSize(element) {
  let value = Number.parseFloat(element.getAttribute("font-size") ?? "");
  if (!Number.isFinite(value) || value <= 0) {
    try {
      value = Number.parseFloat(window.getComputedStyle(element).fontSize);
    } catch {
      /* fall through */
    }
  }
  return Number.isFinite(value) && value > 0 ? value : 16;
}
function parseCanvasFontSize(font) {
  const match = /(?:^|\s)([0-9]*\.?[0-9]+)(px|pt|rem|em)(?:\/[^\s]+)?(?:\s|$)/i.exec(String(font ?? ""));
  if (!match) return null;
  const value = Number(match[1]);
  if (!Number.isFinite(value) || value <= 0) return null;
  const unit = match[2].toLowerCase();
  if (unit === "pt") return (value * 4) / 3;
  if (unit === "rem" || unit === "em") return value * 16;
  return value;
}
function parseCanvasLetterSpacing(spacing, fontSize) {
  const raw = String(spacing ?? "0px").trim().toLowerCase();
  if (!raw || raw === "normal" || raw === "0") return 0;
  const match = /^(-?(?:[0-9]+(?:\.[0-9]+)?|\.[0-9]+))(px|pt|rem|em)$/.exec(raw);
  if (!match) return null;
  const value = Number(match[1]);
  if (!Number.isFinite(value)) return null;
  if (match[2] === "pt") return (value * 4) / 3;
  if (match[2] === "rem") return value * 16;
  if (match[2] === "em") return value * fontSize;
  return value;
}
function recordDeterministicMeasurement(element, api, rect) {
  countMeasurementRead();
  if (measurementReads.length < MAX_READ_SAMPLES) {
    measurementReads.push({
      api,
      xpath: xpath(element),
      status: "deterministic",
      answer: rectMeasurementAnswer(rect),
    });
  } else {
    measurementReadsTruncated += 1;
  }
}
function rectFrom(x, y, widthValue, heightValue) {
  return {
    x,
    y,
    width: widthValue,
    height: heightValue,
    top: y,
    right: x + widthValue,
    bottom: y + heightValue,
    left: x,
  };
}
function unionSvgRect(left, right) {
  if (!right || ![right.x, right.y, right.width, right.height].every(Number.isFinite)) return left;
  if (!left) return { ...right };
  const x = Math.min(left.x, right.x);
  const y = Math.min(left.y, right.y);
  return rectFrom(
    x,
    y,
    Math.max(left.x + left.width, right.x + right.width) - x,
    Math.max(left.y + left.height, right.y + right.height) - y,
  );
}
function multiplySvgMatrix(left, right) {
  return {
    a: left.a * right.a + left.c * right.b,
    b: left.b * right.a + left.d * right.b,
    c: left.a * right.c + left.c * right.d,
    d: left.b * right.c + left.d * right.d,
    e: left.a * right.e + left.c * right.f + left.e,
    f: left.b * right.e + left.d * right.f + left.f,
  };
}
function svgTransformMatrix(element) {
  let matrix = { a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 };
  const text = element.getAttribute("transform") ?? "";
  for (const match of text.matchAll(/(matrix|translate|scale|rotate)\(([^)]*)\)/g)) {
    const values = match[2]
      .split(/[\s,]+/)
      .filter(Boolean)
      .map(Number);
    let next = null;
    if (match[1] === "matrix" && values.length >= 6)
      next = { a: values[0], b: values[1], c: values[2], d: values[3], e: values[4], f: values[5] };
    if (match[1] === "translate")
      next = { a: 1, b: 0, c: 0, d: 1, e: values[0] || 0, f: values[1] || 0 };
    if (match[1] === "scale")
      next = { a: values[0] ?? 1, b: 0, c: 0, d: values[1] ?? values[0] ?? 1, e: 0, f: 0 };
    if (match[1] === "rotate") {
      const angle = ((values[0] || 0) * Math.PI) / 180;
      const cos = Math.cos(angle);
      const sin = Math.sin(angle);
      next = { a: cos, b: sin, c: -sin, d: cos, e: 0, f: 0 };
      if (values.length >= 3) {
        const [cx, cy] = [values[1], values[2]];
        next = multiplySvgMatrix(
          multiplySvgMatrix({ a: 1, b: 0, c: 0, d: 1, e: cx, f: cy }, next),
          { a: 1, b: 0, c: 0, d: 1, e: -cx, f: -cy },
        );
      }
    }
    if (next) matrix = multiplySvgMatrix(matrix, next);
  }
  return matrix;
}
function transformSvgRect(rect, matrix) {
  const points = [
    [rect.x, rect.y],
    [rect.x + rect.width, rect.y],
    [rect.x, rect.y + rect.height],
    [rect.x + rect.width, rect.y + rect.height],
  ].map(([x, y]) => [
    matrix.a * x + matrix.c * y + matrix.e,
    matrix.b * x + matrix.d * y + matrix.f,
  ]);
  const xs = points.map((point) => point[0]);
  const ys = points.map((point) => point[1]);
  const x = Math.min(...xs);
  const y = Math.min(...ys);
  return rectFrom(x, y, Math.max(...xs) - x, Math.max(...ys) - y);
}
function svgNumber(element, name, fallback = 0) {
  const value = Number.parseFloat(element.getAttribute(name) ?? "");
  return Number.isFinite(value) ? value : fallback;
}
function svgTextBBox(element) {
  // A single text run may be wrapped in positioning tspans. Resolve its
  // absolute origin from outer to inner before applying the baseline. Mixed
  // inline runs still use the aggregate estimate, not independent origins.
  let x = svgNumber(element, "x"), y = svgNumber(element, "y");
  let fontSize = measurementFontSize(element);
  let baseline = element.getAttribute("dominant-baseline");
  let anchor = element.getAttribute("text-anchor");
  let run = element;
  for (let depth = 0; depth < 32 && run.childNodes.length === 1; depth++) {
    const span = run.firstChild;
    if (span.localName !== "tspan") break;
    run = span;
    x = svgNumber(span, "x", x);
    y = svgNumber(span, "y", y);
    if (span.hasAttribute("font-size")) fontSize = measurementFontSize(span);
    baseline = span.getAttribute("dominant-baseline") ?? baseline;
    anchor = span.getAttribute("text-anchor") ?? anchor;
  }
  const widthValue = deterministicTextWidth(element.textContent ?? "", fontSize);
  const height = fontSize * 1.2;
  x -= anchor === "middle" ? widthValue / 2 : anchor === "end" ? widthValue : 0;
  y -= baseline === "central" ? height / 2 : fontSize;
  return rectFrom(x, y, widthValue, height);
}
// SVG path data stores just one coordinate for H and V. Resolve endpoints
// in the current user space, including repeated arguments and relative moves.
function straightPathBounds(source) {
  const token = /[MmLlHhVvZz]|[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?/gy;
  let offset = 0, command, x = 0, y = 0, startX = 0, startY = 0, bounds = null;
  function next() {
    while (offset < source.length && /[\s,]/.test(source[offset])) offset++;
    token.lastIndex = offset;
    const part = token.exec(source);
    if (part) offset = token.lastIndex;
    return part?.[0];
  }
  for (;;) {
    let value = next();
    if (value === undefined) return offset === source.length ? bounds : null;
    if (/^[a-z]$/i.test(value)) {
      command = value;
      if (!bounds && !/^[Mm]$/.test(command)) return null;
      if (command === 'z' || command === 'Z') {
        x = startX;
        y = startY;
        command = undefined;
        continue;
      }
      value = next();
    }
    if (!command || !Number.isFinite(Number(value))) return null;
    const relative = command === command.toLowerCase();
    const op = command.toUpperCase();
    if (op !== 'V') x = (relative ? x : 0) + Number(value);
    if (op !== 'H') y = (relative ? y : 0) + Number(op === 'V' ? value : next());
    if (!Number.isFinite(x) || !Number.isFinite(y)) return null;
    if (op === 'M') {
      startX = x;
      startY = y;
      command = relative ? 'l' : 'L';
    }
    bounds = unionSvgRect(bounds, rectFrom(x, y, 0, 0));
  }
}
function svgShapeBBox(element) {
  const tag = element.localName;
  if (tag === "text" || tag === "tspan") return svgTextBBox(element);
  if (tag === "line") {
    const x = Math.min(svgNumber(element, "x1"), svgNumber(element, "x2"));
    const y = Math.min(svgNumber(element, "y1"), svgNumber(element, "y2"));
    return rectFrom(
      x,
      y,
      Math.abs(svgNumber(element, "x2") - svgNumber(element, "x1")),
      Math.abs(svgNumber(element, "y2") - svgNumber(element, "y1")),
    );
  }
  if (tag === "rect" || tag === "image" || tag === "svg")
    return rectFrom(
      svgNumber(element, "x"),
      svgNumber(element, "y"),
      Math.max(0, svgNumber(element, "width")),
      Math.max(0, svgNumber(element, "height")),
    );
  if (tag === "circle")
    return rectFrom(
      svgNumber(element, "cx") - svgNumber(element, "r"),
      svgNumber(element, "cy") - svgNumber(element, "r"),
      svgNumber(element, "r") * 2,
      svgNumber(element, "r") * 2,
    );
  if (tag === "ellipse")
    return rectFrom(
      svgNumber(element, "cx") - svgNumber(element, "rx"),
      svgNumber(element, "cy") - svgNumber(element, "ry"),
      svgNumber(element, "rx") * 2,
      svgNumber(element, "ry") * 2,
    );
  if (tag === "path" || tag === "polygon" || tag === "polyline") {
    const source =
      tag === "path" ? (element.getAttribute("d") ?? "") : (element.getAttribute("points") ?? "");
    if (tag === 'path') {
      const bounds = straightPathBounds(source);
      if (bounds) return bounds;
    }
    const values = source.match(/-?(?:[0-9]*\.)?[0-9]+(?:e[-+]?[0-9]+)?/gi)?.map(Number) ?? [];
    let rect = null;
    for (let index = 0; index + 1 < values.length; index += 2) {
      rect = unionSvgRect(rect, rectFrom(values[index], values[index + 1], 0, 0));
    }
    return rect;
  }
  return null;
}
function svgBBoxLocal(element, depth = 0) {
  if (depth > 64) return null;
  let rect = svgShapeBBox(element);
  if (!["text", "tspan"].includes(element.localName)) {
    for (const child of element.children)
      rect = unionSvgRect(rect, svgBBoxWithTransform(child, depth + 1));
  }
  return rect ?? rectFrom(0, 0, 0, 0);
}
function svgBBoxWithTransform(element, depth = 0) {
  const rect = svgBBoxLocal(element, depth);
  return transformSvgRect(rect, svgTransformMatrix(element));
}
function installSvgMeasurementBridge() {
  const prototype = window.SVGElement?.prototype;
  if (!prototype) return;
  Object.defineProperty(prototype, "getBBox", {
    configurable: true,
    writable: true,
    value() {
      const rect = svgBBoxLocal(this);
      recordDeterministicMeasurement(this, "getBBox", rect);
      return rectObject(rect.x, rect.y, rect.width, rect.height);
    },
  });
  Object.defineProperty(prototype, "getComputedTextLength", {
    configurable: true,
    writable: true,
    value() {
      const fontSize = measurementFontSize(this);
      const widthValue = deterministicTextWidth(this.textContent ?? "", fontSize);
      recordDeterministicMeasurement(
        this,
        "getComputedTextLength",
        rectFrom(0, 0, widthValue, fontSize * 1.2),
      );
      return widthValue;
    },
  });
  Object.defineProperty(prototype, "getSubStringLength", {
    configurable: true,
    writable: true,
    value(start = 0, length) {
      const text = this.textContent ?? "";
      const end = length === undefined ? text.length : start + Math.max(0, length);
      return deterministicTextWidth(text.slice(start, end), measurementFontSize(this));
    },
  });
}
installSvgMeasurementBridge();

// jsdom has no raster canvas. Provide standards-shaped 2D canvas and offscreen
// canvas contexts that validate state, record calls, and rasterize nothing.
// Unsupported context kinds (such as webgl) return null and are recorded.
const EMPTY_PNG_BASE64 = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAAC0lEQVR42mNgAAIAAAUAAen63NgAAAAASUVORK5CYII=';
const EMPTY_PNG_BYTES = Uint8Array.from(Buffer.from(EMPTY_PNG_BASE64, 'base64'));
const CANVAS_MAX_IMAGE_DATA_PIXELS = 16 * 1024 * 1024;
const CANVAS_MAX_STATE_STACK = 1024;
const CANVAS_TOKEN = Symbol('dui.canvas');

const CANVAS_COMPOSITE_OPS = new Set([
  'source-over', 'source-in', 'source-out', 'source-atop',
  'destination-over', 'destination-in', 'destination-out', 'destination-atop',
  'lighter', 'copy', 'xor', 'multiply', 'screen', 'overlay',
  'darken', 'lighten', 'color-dodge', 'color-burn', 'hard-light', 'soft-light',
  'difference', 'exclusion', 'hue', 'saturation', 'color', 'luminosity',
]);
const CANVAS_LINE_CAPS = new Set(['butt', 'round', 'square']);
const CANVAS_LINE_JOINS = new Set(['miter', 'round', 'bevel']);
const CANVAS_TEXT_ALIGNS = new Set(['start', 'end', 'left', 'right', 'center']);
const CANVAS_TEXT_BASELINES = new Set(['top', 'hanging', 'middle', 'alphabetic', 'ideographic', 'bottom']);
const CANVAS_DIRECTIONS = new Set(['ltr', 'rtl', 'inherit']);
const CANVAS_SMOOTHING_QUALITIES = new Set(['low', 'medium', 'high']);
const CANVAS_FONT_KERNINGS = new Set(['auto', 'normal', 'none']);
const CANVAS_FONT_STRETCHES = new Set([
  'ultra-condensed', 'extra-condensed', 'condensed', 'semi-condensed',
  'normal', 'semi-expanded', 'expanded', 'extra-expanded', 'ultra-expanded',
]);
const CANVAS_FONT_VARIANT_CAPS = new Set([
  'normal', 'small-caps', 'all-small-caps', 'petite-caps',
  'all-petite-caps', 'unicase', 'titling-caps',
]);
const CANVAS_TEXT_RENDERINGS = new Set([
  'auto', 'optimizeSpeed', 'optimizeLegibility', 'geometricPrecision',
]);
const CANVAS_PATTERN_REPETITIONS = new Set(['', 'repeat', 'repeat-x', 'repeat-y', 'no-repeat']);
const CANVAS_SYSTEM_FONTS = new Set([
  'caption', 'icon', 'menu', 'message-box', 'small-caption', 'status-bar',
]);
const CANVAS_FONT_SIZE_PATTERN = /(?:^|\s)(?:[0-9]*\.?[0-9]+(?:px|pt|pc|in|cm|mm|q|rem|em|ex|ch|lh|rlh|vw|vh|vmin|vmax|%)|xx-small|x-small|small|medium|large|x-large|xx-large|xxx-large|smaller|larger)(?:\/[^\s]+)?(?:\s+\S)/i;

function isValidCanvasFont(value) {
  const trimmed = String(value ?? '').trim();
  if (!trimmed) return false;
  if (CANVAS_SYSTEM_FONTS.has(trimmed.toLowerCase())) return true;
  return CANVAS_FONT_SIZE_PATTERN.test(trimmed);
}

function normalizeCanvasLength(value, fallback = 0) {
  const n = Math.trunc(Number(value));
  return Number.isFinite(n) && n >= 0 ? n : fallback;
}

function normalizeMatrix2D(init) {
  if (init === undefined || init === null) return [1, 0, 0, 1, 0, 0];
  if (typeof init === 'string') {
    const trimmed = init.trim();
    if (!trimmed || trimmed === 'none') return [1, 0, 0, 1, 0, 0];
    const match = /^matrix\(\s*([^)]+)\s*\)$/i.exec(trimmed);
    if (match) {
      const nums = match[1].split(/[\s,]+/).map(Number);
      if (nums.length === 6 && nums.every(Number.isFinite)) return nums;
    }
    throw new window.DOMException(`Failed to parse '${init}' as a DOMMatrix`, 'SyntaxError');
  }
  if (Array.isArray(init) || ArrayBuffer.isView(init)) {
    const nums = Array.from(init, Number);
    if (nums.length === 6) return nums;
    if (nums.length === 16) return [nums[0], nums[1], nums[4], nums[5], nums[12], nums[13]];
    throw new window.TypeError('DOMMatrix sequence must contain 6 or 16 numbers');
  }
  if (typeof init === 'object') {
    return [
      Number(init.a ?? init.m11 ?? 1),
      Number(init.b ?? init.m12 ?? 0),
      Number(init.c ?? init.m21 ?? 0),
      Number(init.d ?? init.m22 ?? 1),
      Number(init.e ?? init.m41 ?? 0),
      Number(init.f ?? init.m42 ?? 0),
    ];
  }
  return [1, 0, 0, 1, 0, 0];
}

function multiply2D(left, right) {
  return [
    left[0] * right[0] + left[2] * right[1],
    left[1] * right[0] + left[3] * right[1],
    left[0] * right[2] + left[2] * right[3],
    left[1] * right[2] + left[3] * right[3],
    left[0] * right[4] + left[2] * right[5] + left[4],
    left[1] * right[4] + left[3] * right[5] + left[5],
  ];
}

const matrixStorage = new WeakMap();
class RecordingDOMMatrixReadOnly {
  constructor(init) {
    matrixStorage.set(this, normalizeMatrix2D(init));
  }
  get [Symbol.toStringTag]() { return 'DOMMatrixReadOnly'; }
  get a() { return matrixStorage.get(this)[0]; }
  get b() { return matrixStorage.get(this)[1]; }
  get c() { return matrixStorage.get(this)[2]; }
  get d() { return matrixStorage.get(this)[3]; }
  get e() { return matrixStorage.get(this)[4]; }
  get f() { return matrixStorage.get(this)[5]; }
  get m11() { return this.a; }
  get m12() { return this.b; }
  get m13() { return 0; }
  get m14() { return 0; }
  get m21() { return this.c; }
  get m22() { return this.d; }
  get m23() { return 0; }
  get m24() { return 0; }
  get m31() { return 0; }
  get m32() { return 0; }
  get m33() { return 1; }
  get m34() { return 0; }
  get m41() { return this.e; }
  get m42() { return this.f; }
  get m43() { return 0; }
  get m44() { return 1; }
  get is2D() { return true; }
  get isIdentity() {
    const [a, b, c, d, e, f] = matrixStorage.get(this);
    return a === 1 && b === 0 && c === 0 && d === 1 && e === 0 && f === 0;
  }
  multiply(other) { return new RecordingDOMMatrix(multiply2D(matrixStorage.get(this), normalizeMatrix2D(other))); }
  translate(tx = 0, ty = 0) { return new RecordingDOMMatrix(multiply2D(matrixStorage.get(this), [1, 0, 0, 1, Number(tx) || 0, Number(ty) || 0])); }
  scale(sx = 1, sy = sx) { return new RecordingDOMMatrix(multiply2D(matrixStorage.get(this), [Number(sx), 0, 0, Number(sy), 0, 0])); }
  rotate(rotZ = 0) {
    const rad = (Number(rotZ) * Math.PI) / 180;
    const cos = Math.cos(rad);
    const sin = Math.sin(rad);
    return new RecordingDOMMatrix(multiply2D(matrixStorage.get(this), [cos, sin, -sin, cos, 0, 0]));
  }
  flipX() { return new RecordingDOMMatrix(multiply2D(matrixStorage.get(this), [-1, 0, 0, 1, 0, 0])); }
  flipY() { return new RecordingDOMMatrix(multiply2D(matrixStorage.get(this), [1, 0, 0, -1, 0, 0])); }
  inverse() {
    const [a, b, c, d, e, f] = matrixStorage.get(this);
    const det = a * d - b * c;
    if (!Number.isFinite(det) || det === 0) return new RecordingDOMMatrix([NaN, NaN, NaN, NaN, NaN, NaN]);
    return new RecordingDOMMatrix([
      d / det,
      -b / det,
      -c / det,
      a / det,
      (c * f - d * e) / det,
      (b * e - a * f) / det,
    ]);
  }
  transformPoint(point = {}) {
    const x = Number(point.x ?? 0);
    const y = Number(point.y ?? 0);
    const z = Number(point.z ?? 0);
    const w = Number(point.w ?? 1);
    const [a, b, c, d, e, f] = matrixStorage.get(this);
    return new window.DOMPoint(a * x + c * y + e * w, b * x + d * y + f * w, z, w);
  }
  toFloat32Array() {
    const [a, b, c, d, e, f] = matrixStorage.get(this);
    return new Float32Array([a, b, 0, 0, c, d, 0, 0, 0, 0, 1, 0, e, f, 0, 1]);
  }
  toFloat64Array() {
    const [a, b, c, d, e, f] = matrixStorage.get(this);
    return new Float64Array([a, b, 0, 0, c, d, 0, 0, 0, 0, 1, 0, e, f, 0, 1]);
  }
  toJSON() {
    return {
      a: this.a, b: this.b, c: this.c, d: this.d, e: this.e, f: this.f,
      m11: this.m11, m12: this.m12, m13: 0, m14: 0,
      m21: this.m21, m22: this.m22, m23: 0, m24: 0,
      m31: 0, m32: 0, m33: 1, m34: 0,
      m41: this.m41, m42: this.m42, m43: 0, m44: 1,
      is2D: true, isIdentity: this.isIdentity,
    };
  }
  toString() {
    const [a, b, c, d, e, f] = matrixStorage.get(this);
    return `matrix(${a}, ${b}, ${c}, ${d}, ${e}, ${f})`;
  }
  static fromMatrix(other) { return new RecordingDOMMatrixReadOnly(other); }
}

class RecordingDOMMatrix extends RecordingDOMMatrixReadOnly {
  get [Symbol.toStringTag]() { return 'DOMMatrix'; }
  get a() { return super.a; }
  set a(v) { matrixStorage.get(this)[0] = Number(v); }
  get b() { return super.b; }
  set b(v) { matrixStorage.get(this)[1] = Number(v); }
  get c() { return super.c; }
  set c(v) { matrixStorage.get(this)[2] = Number(v); }
  get d() { return super.d; }
  set d(v) { matrixStorage.get(this)[3] = Number(v); }
  get e() { return super.e; }
  set e(v) { matrixStorage.get(this)[4] = Number(v); }
  get f() { return super.f; }
  set f(v) { matrixStorage.get(this)[5] = Number(v); }
  get m11() { return this.a; }
  set m11(v) { this.a = v; }
  get m12() { return this.b; }
  set m12(v) { this.b = v; }
  get m21() { return this.c; }
  set m21(v) { this.c = v; }
  get m22() { return this.d; }
  set m22(v) { this.d = v; }
  get m41() { return this.e; }
  set m41(v) { this.e = v; }
  get m42() { return this.f; }
  set m42(v) { this.f = v; }
  multiplySelf(other) { matrixStorage.set(this, multiply2D(matrixStorage.get(this), normalizeMatrix2D(other))); return this; }
  preMultiplySelf(other) { matrixStorage.set(this, multiply2D(normalizeMatrix2D(other), matrixStorage.get(this))); return this; }
  translateSelf(tx = 0, ty = 0) { matrixStorage.set(this, multiply2D(matrixStorage.get(this), [1, 0, 0, 1, Number(tx) || 0, Number(ty) || 0])); return this; }
  scaleSelf(sx = 1, sy = sx) { matrixStorage.set(this, multiply2D(matrixStorage.get(this), [Number(sx), 0, 0, Number(sy), 0, 0])); return this; }
  rotateSelf(rotZ = 0) {
    const rad = (Number(rotZ) * Math.PI) / 180;
    const cos = Math.cos(rad);
    const sin = Math.sin(rad);
    matrixStorage.set(this, multiply2D(matrixStorage.get(this), [cos, sin, -sin, cos, 0, 0]));
    return this;
  }
  invertSelf() { matrixStorage.set(this, matrixStorage.get(this.inverse())); return this; }
  static fromMatrix(other) { return new RecordingDOMMatrix(other); }
}

// SVG factories create detached values. They require no layout and share
// the same affine arithmetic as canvas transforms.
class RecordingDOMPointReadOnly {
  constructor(x = 0, y = 0, z = 0, w = 1) {
    pointStorage.set(this, [Number(x), Number(y), Number(z), Number(w)]);
  }
  static fromPoint(point = {}) { return new this(point.x, point.y, point.z, point.w); }
  get [Symbol.toStringTag]() { return 'DOMPointReadOnly'; }
  get x() { return pointStorage.get(this)[0]; }
  get y() { return pointStorage.get(this)[1]; }
  get z() { return pointStorage.get(this)[2]; }
  get w() { return pointStorage.get(this)[3]; }
  matrixTransform(matrix = {}) { return window.DOMMatrix.fromMatrix(matrix).transformPoint(this); }
  toJSON() { return { x: this.x, y: this.y, z: this.z, w: this.w }; }
}
const pointStorage = new WeakMap();
class RecordingDOMPoint extends RecordingDOMPointReadOnly {
  get [Symbol.toStringTag]() { return 'DOMPoint'; }
  get x() { return super.x; }
  set x(value) { pointStorage.get(this)[0] = Number(value); }
  get y() { return super.y; }
  set y(value) { pointStorage.get(this)[1] = Number(value); }
  get z() { return super.z; }
  set z(value) { pointStorage.get(this)[2] = Number(value); }
  get w() { return super.w; }
  set w(value) { pointStorage.get(this)[3] = Number(value); }
}
function installGeometryInterfaces() {
  if (!window.DOMMatrixReadOnly) define('DOMMatrixReadOnly', RecordingDOMMatrixReadOnly);
  if (!window.DOMMatrix) define('DOMMatrix', RecordingDOMMatrix);
  if (!window.DOMPointReadOnly) define('DOMPointReadOnly', RecordingDOMPointReadOnly);
  if (!window.DOMPoint) define('DOMPoint', RecordingDOMPoint);
  const svgRoot = window.SVGSVGElement?.prototype;
  if (svgRoot && !svgRoot.createSVGMatrix) {
    svgRoot.createSVGMatrix = function createSVGMatrix() { return new window.DOMMatrix(); };
  }
  if (svgRoot && !svgRoot.createSVGPoint) {
    svgRoot.createSVGPoint = function createSVGPoint() { return new window.DOMPoint(); };
  }
}
installGeometryInterfaces();

class RecordingImageData {
  constructor(first, second, third, fourth) {
    const ClampedArray = window.Uint8ClampedArray ?? Uint8ClampedArray;
    if (first instanceof ClampedArray || first instanceof Uint8ClampedArray) {
      const sw = Math.trunc(Number(second));
      if (!Number.isFinite(sw) || sw <= 0) {
        throw new window.DOMException('The source width is 0 or invalid.', 'IndexSizeError');
      }
      if (first.length === 0 || first.length % 4 !== 0 || (first.length / 4) % sw !== 0) {
        throw new window.DOMException('The input data length is not a multiple of (4 * width).', 'IndexSizeError');
      }
      const computedHeight = first.length / 4 / sw;
      const sh = third !== undefined && typeof third !== 'object' ? Math.trunc(Number(third)) : computedHeight;
      if (!Number.isFinite(sh) || sh <= 0 || sh !== computedHeight) {
        throw new window.DOMException('The source height does not match the input data length.', 'IndexSizeError');
      }
      const settings = typeof third === 'object' ? third : fourth;
      this.width = sw;
      this.height = sh;
      this.data = first;
      this.colorSpace = settings?.colorSpace ?? 'srgb';
      return;
    }
    const sw = Math.trunc(Number(first));
    const sh = Math.trunc(Number(second));
    if (!Number.isFinite(sw) || !Number.isFinite(sh) || sw <= 0 || sh <= 0) {
      throw new window.DOMException('The source width or height is 0 or invalid.', 'IndexSizeError');
    }
    if (sw * sh > CANVAS_MAX_IMAGE_DATA_PIXELS) {
      throw new window.RangeError('ImageData size exceeds worker limit');
    }
    const settings = typeof third === 'object' ? third : undefined;
    this.width = sw;
    this.height = sh;
    this.data = new ClampedArray(sw * sh * 4);
    this.colorSpace = settings?.colorSpace ?? 'srgb';
  }
  get [Symbol.toStringTag]() { return 'ImageData'; }
}

class RecordingTextMetrics {
  constructor(token, widthValue, fontSize) {
    if (token !== CANVAS_TOKEN) throw new window.TypeError('Illegal constructor');
    const measurable = Number.isFinite(widthValue) && Number.isFinite(fontSize);
    this.width = measurable ? widthValue : NaN;
    this.actualBoundingBoxLeft = measurable ? 0 : NaN;
    this.actualBoundingBoxRight = measurable ? widthValue : NaN;
    this.fontBoundingBoxAscent = measurable ? fontSize * 0.8 : NaN;
    this.fontBoundingBoxDescent = measurable ? fontSize * 0.2 : NaN;
    this.actualBoundingBoxAscent = measurable ? fontSize * 0.8 : NaN;
    this.actualBoundingBoxDescent = measurable ? fontSize * 0.2 : NaN;
    this.emHeightAscent = measurable ? fontSize * 0.8 : NaN;
    this.emHeightDescent = measurable ? fontSize * 0.2 : NaN;
    this.hangingBaseline = measurable ? fontSize * 0.64 : NaN;
    this.alphabeticBaseline = measurable ? 0 : NaN;
    this.ideographicBaseline = measurable ? -fontSize * 0.2 : NaN;
  }
  get [Symbol.toStringTag]() { return 'TextMetrics'; }
}

const gradientStops = new WeakMap();
class RecordingCanvasGradient {
  constructor(token, kind, coordinates) {
    if (token !== CANVAS_TOKEN) throw new window.TypeError('Illegal constructor');
    gradientStops.set(this, { kind, coordinates, stops: [] });
  }
  get [Symbol.toStringTag]() { return 'CanvasGradient'; }
  addColorStop(offset, color) {
    const n = Number(offset);
    if (!Number.isFinite(n) || n < 0 || n > 1) {
      throw new window.DOMException('The provided offset is outside the range [0, 1].', 'IndexSizeError');
    }
    gradientStops.get(this).stops.push({ offset: n, color: String(color) });
  }
}

const patternTransforms = new WeakMap();
class RecordingCanvasPattern {
  constructor(token) {
    if (token !== CANVAS_TOKEN) throw new window.TypeError('Illegal constructor');
    patternTransforms.set(this, [1, 0, 0, 1, 0, 0]);
  }
  get [Symbol.toStringTag]() { return 'CanvasPattern'; }
  setTransform(matrix) {
    patternTransforms.set(this, normalizeMatrix2D(matrix));
  }
}

class RecordingPath2D {
  constructor() {}
  get [Symbol.toStringTag]() { return 'Path2D'; }
  addPath() {}
  closePath() {}
  moveTo() {}
  lineTo() {}
  bezierCurveTo() {}
  quadraticCurveTo() {}
  arc() {}
  arcTo() {}
  ellipse() {}
  rect() {}
  roundRect() {}
}
function installCanvasInterfaces() {
  if (!window.ImageData) define('ImageData', RecordingImageData);
  if (!window.TextMetrics) define('TextMetrics', RecordingTextMetrics);
  if (!window.CanvasGradient) define('CanvasGradient', RecordingCanvasGradient);
  if (!window.CanvasPattern) define('CanvasPattern', RecordingCanvasPattern);
  if (!window.Path2D) define('Path2D', state.canvasFrame === true ? observePaths(RecordingPath2D) : RecordingPath2D);
}
installCanvasInterfaces();

const canvasRecords = new WeakMap();
const trackedCanvases = [];
const contextInternals = new WeakMap();
let frameSurfaces = 0;

function ensureCanvasRecord(canvas, kind = 'html-canvas') {
  let record = canvasRecords.get(canvas);
  if (!record) {
    record = {
      canvas,
      kind,
      contextType: null,
      context2d: null,
      contextRequests: [],
      unsupportedContextRequests: [],
      controlTransferred: false,
      pixelReads: 0,
      unresolvedPathQueries: 0,
      callTotal: 0,
      callsByKind: Object.create(null),
      callsByMethod: Object.create(null),
      exports: [],
      textMetrics: { deterministic: 0, unresolved: 0 },
    };
    canvasRecords.set(canvas, record);
    trackedCanvases.push(record);
  }
  return record;
}

function sortedCountMap(counts) {
  const out = {};
  for (const key of Object.keys(counts).sort()) out[key] = counts[key];
  return out;
}

function recordCanvasCall(record, kind, method) {
  record.callTotal += 1;
  record.callsByKind[kind] = (record.callsByKind[kind] ?? 0) + 1;
  record.callsByMethod[method] = (record.callsByMethod[method] ?? 0) + 1;
}

function recordCanvasExport(record, method, type, requestedType) {
  const entry = { method, type, empty: true };
  if (requestedType && requestedType !== type) entry.requestedType = requestedType;
  record.exports.push(entry);
}

function defaultCanvasState() {
  return {
    fillStyle: '#000000',
    strokeStyle: '#000000',
    globalAlpha: 1,
    globalCompositeOperation: 'source-over',
    lineWidth: 1,
    lineCap: 'butt',
    lineJoin: 'miter',
    miterLimit: 10,
    lineDashOffset: 0,
    shadowBlur: 0,
    shadowColor: 'rgba(0, 0, 0, 0)',
    shadowOffsetX: 0,
    shadowOffsetY: 0,
    font: '10px sans-serif',
    textAlign: 'start',
    textBaseline: 'alphabetic',
    direction: 'inherit',
    letterSpacing: '0px',
    wordSpacing: '0px',
    fontKerning: 'auto',
    fontStretch: 'normal',
    fontVariantCaps: 'normal',
    textRendering: 'auto',
    imageSmoothingEnabled: true,
    imageSmoothingQuality: 'low',
    filter: 'none',
    lineDash: [],
    matrix: [1, 0, 0, 1, 0, 0],
  };
}

function cloneCanvasState(state) {
  return {
    ...state,
    lineDash: [...state.lineDash],
    matrix: [...state.matrix],
  };
}

function normalizeContextAttributes(options) {
  const raw = options && typeof options === 'object' ? options : {};
  return {
    alpha: raw.alpha === undefined ? true : Boolean(raw.alpha),
    colorSpace: raw.colorSpace === 'display-p3' ? 'display-p3' : 'srgb',
    desynchronized: Boolean(raw.desynchronized),
    willReadFrequently: Boolean(raw.willReadFrequently),
  };
}

function canvasFrameBlockReason(record) {
  if (record?.controlTransferred) return 'control-transferred';
  if (record?.unsupportedContextRequests.length) return 'unsupported-context-request';
  if (record?.unresolvedPathQueries) return 'unresolved-path-query';
  if (record?.pixelReads) return 'pixel-read';
  if (record?.exports.length) return 'pixel-export';
  if (record?.textMetrics.unresolved) return 'unresolved-text-metrics';
}

function readableCanvasFrame(canvas) {
  const record = canvasRecords.get(canvas);
  const internal = contextInternals.get(record?.context2d);
  if (!internal?.frame || canvasFrameBlockReason(record)) return;
  if (internal.dimensions?.takeRecords().length) internal.frame.reject('attribute-resize');
  return internal.frame;
}

// Copy the intrinsic bitmap size without asking the application for properties.
// An own width/height getter can change the source during observation.
const canvasSizeGetters = {};
function canvasSourceFrame(canvas, destination) {
  const source = readableCanvasFrame(canvas);
  if (!source || source === destination || source.sourceCount) return;
  const size = offscreenSizes.get(canvas);
  const width = size ? size.width : canvasSizeGetters.width?.call(canvas);
  const height = size ? size.height : canvasSizeGetters.height?.call(canvas);
  return source.evidence(width, height).frame;
}

function resetCanvasContextBitmap(context) {
  const internal = contextInternals.get(context);
  if (!internal) return;
  internal.stack.length = 0;
  internal.state = defaultCanvasState();
  if (internal.frame) {
    internal.dimensions?.takeRecords();
    internal.frame = new CanvasFrame(defaultCanvasState(), gradientStops, canvasSourceFrame);
  }
}

function createRecordingContext2DClass(tagName) {
  return class RecordingContext2D {
    constructor(token, canvas, record, options) {
      if (token !== CANVAS_TOKEN) throw new window.TypeError('Illegal constructor');
      contextInternals.set(this, {
        canvas,
        record,
        attributes: normalizeContextAttributes(options),
        state: defaultCanvasState(),
        stack: [],
      });
      if (state.canvasFrame === true && frameSurfaces < 8) {
        const internal = contextInternals.get(this);
        if (!internal.attributes.alpha || internal.attributes.colorSpace !== 'srgb') return;
        frameSurfaces++;
        internal.frame = new CanvasFrame(defaultCanvasState(), gradientStops, canvasSourceFrame);
        if (record.kind !== 'html-canvas') return;
        // Attribute writes bypass the IDL reset hook. Fail closed even on a same-size write.
        internal.dimensions = new window.MutationObserver(() => internal.frame.reject('attribute-resize'));
        internal.dimensions.observe(canvas, { attributes: true, attributeFilter: ['width', 'height'] });
      }
    }
    get [Symbol.toStringTag]() { return tagName; }
    get canvas() { return contextInternals.get(this).canvas; }

    get fillStyle() { return contextInternals.get(this).state.fillStyle; }
    set fillStyle(value) {
      const internal = contextInternals.get(this);
      if (typeof value === 'string') {
        if (value.trim()) internal.state.fillStyle = value;
      } else if (value instanceof RecordingCanvasGradient || value instanceof RecordingCanvasPattern) {
        internal.state.fillStyle = value;
      }
    }
    get strokeStyle() { return contextInternals.get(this).state.strokeStyle; }
    set strokeStyle(value) {
      const internal = contextInternals.get(this);
      if (typeof value === 'string') {
        if (value.trim()) internal.state.strokeStyle = value;
      } else if (value instanceof RecordingCanvasGradient || value instanceof RecordingCanvasPattern) {
        internal.state.strokeStyle = value;
      }
    }
    get globalAlpha() { return contextInternals.get(this).state.globalAlpha; }
    set globalAlpha(value) {
      const n = Number(value);
      if (Number.isFinite(n) && n >= 0 && n <= 1) contextInternals.get(this).state.globalAlpha = n;
    }
    get globalCompositeOperation() { return contextInternals.get(this).state.globalCompositeOperation; }
    set globalCompositeOperation(value) {
      const s = String(value);
      if (CANVAS_COMPOSITE_OPS.has(s)) contextInternals.get(this).state.globalCompositeOperation = s;
    }
    get lineWidth() { return contextInternals.get(this).state.lineWidth; }
    set lineWidth(value) {
      const n = Number(value);
      if (Number.isFinite(n) && n > 0) contextInternals.get(this).state.lineWidth = n;
    }
    get lineCap() { return contextInternals.get(this).state.lineCap; }
    set lineCap(value) {
      const s = String(value);
      if (CANVAS_LINE_CAPS.has(s)) contextInternals.get(this).state.lineCap = s;
    }
    get lineJoin() { return contextInternals.get(this).state.lineJoin; }
    set lineJoin(value) {
      const s = String(value);
      if (CANVAS_LINE_JOINS.has(s)) contextInternals.get(this).state.lineJoin = s;
    }
    get miterLimit() { return contextInternals.get(this).state.miterLimit; }
    set miterLimit(value) {
      const n = Number(value);
      if (Number.isFinite(n) && n > 0) contextInternals.get(this).state.miterLimit = n;
    }
    get lineDashOffset() { return contextInternals.get(this).state.lineDashOffset; }
    set lineDashOffset(value) {
      const n = Number(value);
      if (Number.isFinite(n)) contextInternals.get(this).state.lineDashOffset = n;
    }
    get shadowBlur() { return contextInternals.get(this).state.shadowBlur; }
    set shadowBlur(value) {
      const n = Number(value);
      if (Number.isFinite(n) && n >= 0) contextInternals.get(this).state.shadowBlur = n;
    }
    get shadowColor() { return contextInternals.get(this).state.shadowColor; }
    set shadowColor(value) {
      const s = String(value ?? '').trim();
      if (s) contextInternals.get(this).state.shadowColor = s;
    }
    get shadowOffsetX() { return contextInternals.get(this).state.shadowOffsetX; }
    set shadowOffsetX(value) {
      const n = Number(value);
      if (Number.isFinite(n)) contextInternals.get(this).state.shadowOffsetX = n;
    }
    get shadowOffsetY() { return contextInternals.get(this).state.shadowOffsetY; }
    set shadowOffsetY(value) {
      const n = Number(value);
      if (Number.isFinite(n)) contextInternals.get(this).state.shadowOffsetY = n;
    }
    get font() { return contextInternals.get(this).state.font; }
    set font(value) {
      const s = String(value ?? '').trim();
      if (isValidCanvasFont(s)) contextInternals.get(this).state.font = s;
    }
    get textAlign() { return contextInternals.get(this).state.textAlign; }
    set textAlign(value) {
      const s = String(value);
      if (CANVAS_TEXT_ALIGNS.has(s)) contextInternals.get(this).state.textAlign = s;
    }
    get textBaseline() { return contextInternals.get(this).state.textBaseline; }
    set textBaseline(value) {
      const s = String(value);
      if (CANVAS_TEXT_BASELINES.has(s)) contextInternals.get(this).state.textBaseline = s;
    }
    get direction() { return contextInternals.get(this).state.direction; }
    set direction(value) {
      const s = String(value);
      if (CANVAS_DIRECTIONS.has(s)) contextInternals.get(this).state.direction = s;
    }
    get letterSpacing() { return contextInternals.get(this).state.letterSpacing; }
    set letterSpacing(value) {
      const s = String(value ?? '').trim();
      if (s) contextInternals.get(this).state.letterSpacing = s;
    }
    get wordSpacing() { return contextInternals.get(this).state.wordSpacing; }
    set wordSpacing(value) {
      const s = String(value ?? '').trim();
      if (s) contextInternals.get(this).state.wordSpacing = s;
    }
    get fontKerning() { return contextInternals.get(this).state.fontKerning; }
    set fontKerning(value) {
      const s = String(value);
      if (CANVAS_FONT_KERNINGS.has(s)) contextInternals.get(this).state.fontKerning = s;
    }
    get fontStretch() { return contextInternals.get(this).state.fontStretch; }
    set fontStretch(value) {
      const s = String(value);
      if (CANVAS_FONT_STRETCHES.has(s)) contextInternals.get(this).state.fontStretch = s;
    }
    get fontVariantCaps() { return contextInternals.get(this).state.fontVariantCaps; }
    set fontVariantCaps(value) {
      const s = String(value);
      if (CANVAS_FONT_VARIANT_CAPS.has(s)) contextInternals.get(this).state.fontVariantCaps = s;
    }
    get textRendering() { return contextInternals.get(this).state.textRendering; }
    set textRendering(value) {
      const s = String(value);
      if (CANVAS_TEXT_RENDERINGS.has(s)) contextInternals.get(this).state.textRendering = s;
    }
    get imageSmoothingEnabled() { return contextInternals.get(this).state.imageSmoothingEnabled; }
    set imageSmoothingEnabled(value) { contextInternals.get(this).state.imageSmoothingEnabled = Boolean(value); }
    get imageSmoothingQuality() { return contextInternals.get(this).state.imageSmoothingQuality; }
    set imageSmoothingQuality(value) {
      const s = String(value);
      if (CANVAS_SMOOTHING_QUALITIES.has(s)) contextInternals.get(this).state.imageSmoothingQuality = s;
    }
    get filter() { return contextInternals.get(this).state.filter; }
    set filter(value) {
      const s = String(value ?? '').trim();
      if (s) contextInternals.get(this).state.filter = s;
    }

    save() {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'state', 'save');
      if (internal.stack.length < CANVAS_MAX_STATE_STACK) {
        internal.stack.push(cloneCanvasState(internal.state));
      }
    }
    restore() {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'state', 'restore');
      if (internal.stack.length > 0) internal.state = internal.stack.pop();
    }
    reset() {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'state', 'reset');
      resetCanvasContextBitmap(this);
    }

    scale(x, y) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'transform', 'scale');
      const nx = Number(x);
      const ny = Number(y);
      if (Number.isFinite(nx) && Number.isFinite(ny)) {
        internal.state.matrix = multiply2D(internal.state.matrix, [nx, 0, 0, ny, 0, 0]);
      }
    }
    rotate(angle) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'transform', 'rotate');
      const n = Number(angle);
      if (Number.isFinite(n)) {
        const cos = Math.cos(n);
        const sin = Math.sin(n);
        internal.state.matrix = multiply2D(internal.state.matrix, [cos, sin, -sin, cos, 0, 0]);
      }
    }
    translate(x, y) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'transform', 'translate');
      const nx = Number(x);
      const ny = Number(y);
      if (Number.isFinite(nx) && Number.isFinite(ny)) {
        internal.state.matrix = multiply2D(internal.state.matrix, [1, 0, 0, 1, nx, ny]);
      }
    }
    transform(a, b, c, d, e, f) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'transform', 'transform');
      const vals = [Number(a), Number(b), Number(c), Number(d), Number(e), Number(f)];
      if (vals.every(Number.isFinite)) {
        internal.state.matrix = multiply2D(internal.state.matrix, vals);
      }
    }
    setTransform(a, b, c, d, e, f) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'transform', 'setTransform');
      if (arguments.length === 0) {
        internal.state.matrix = [1, 0, 0, 1, 0, 0];
        return;
      }
      if (arguments.length === 1 && typeof a === 'object' && a !== null) {
        const vals = normalizeMatrix2D(a);
        if (vals.every(Number.isFinite)) internal.state.matrix = vals;
        return;
      }
      const vals = [Number(a), Number(b), Number(c), Number(d), Number(e), Number(f)];
      if (vals.every(Number.isFinite)) internal.state.matrix = vals;
    }
    resetTransform() {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'transform', 'resetTransform');
      internal.state.matrix = [1, 0, 0, 1, 0, 0];
    }
    getTransform() {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'query', 'getTransform');
      return new RecordingDOMMatrix(internal.state.matrix);
    }

    setLineDash(segments) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'style', 'setLineDash');
      if (segments == null || typeof segments[Symbol.iterator] !== 'function') {
        throw new window.TypeError("Failed to execute 'setLineDash': argument is not iterable.");
      }
      const parsed = [];
      for (const item of segments) {
        const n = Number(item);
        if (!Number.isFinite(n) || n < 0) return;
        parsed.push(n);
      }
      internal.state.lineDash = parsed.length % 2 === 1 ? parsed.concat(parsed) : parsed;
    }
    getLineDash() {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'query', 'getLineDash');
      return [...internal.state.lineDash];
    }

    clearRect() { recordCanvasCall(contextInternals.get(this).record, 'draw', 'clearRect'); }
    fillRect() { recordCanvasCall(contextInternals.get(this).record, 'draw', 'fillRect'); }
    strokeRect() { recordCanvasCall(contextInternals.get(this).record, 'draw', 'strokeRect'); }

    beginPath() { recordCanvasCall(contextInternals.get(this).record, 'path', 'beginPath'); }
    closePath() { recordCanvasCall(contextInternals.get(this).record, 'path', 'closePath'); }
    moveTo() { recordCanvasCall(contextInternals.get(this).record, 'path', 'moveTo'); }
    lineTo() { recordCanvasCall(contextInternals.get(this).record, 'path', 'lineTo'); }
    bezierCurveTo() { recordCanvasCall(contextInternals.get(this).record, 'path', 'bezierCurveTo'); }
    quadraticCurveTo() { recordCanvasCall(contextInternals.get(this).record, 'path', 'quadraticCurveTo'); }
    arc() { recordCanvasCall(contextInternals.get(this).record, 'path', 'arc'); }
    arcTo() { recordCanvasCall(contextInternals.get(this).record, 'path', 'arcTo'); }
    ellipse() { recordCanvasCall(contextInternals.get(this).record, 'path', 'ellipse'); }
    rect() { recordCanvasCall(contextInternals.get(this).record, 'path', 'rect'); }
    roundRect() { recordCanvasCall(contextInternals.get(this).record, 'path', 'roundRect'); }

    fill() { recordCanvasCall(contextInternals.get(this).record, 'draw', 'fill'); }
    stroke() { recordCanvasCall(contextInternals.get(this).record, 'draw', 'stroke'); }
    clip() { recordCanvasCall(contextInternals.get(this).record, 'draw', 'clip'); }
    isPointInPath() {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'query', 'isPointInPath');
      internal.record.unresolvedPathQueries++;
      return false;
    }
    isPointInStroke() {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'query', 'isPointInStroke');
      internal.record.unresolvedPathQueries++;
      return false;
    }
    drawFocusIfNeeded() { recordCanvasCall(contextInternals.get(this).record, 'query', 'drawFocusIfNeeded'); }
    scrollPathIntoView() { recordCanvasCall(contextInternals.get(this).record, 'query', 'scrollPathIntoView'); }

    fillText() { recordCanvasCall(contextInternals.get(this).record, 'text', 'fillText'); }
    strokeText() { recordCanvasCall(contextInternals.get(this).record, 'text', 'strokeText'); }
    measureText(text) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'text', 'measureText');
      const fontSize = parseCanvasFontSize(internal.state.font);
      const letterSpacingPx = fontSize === null ? null : parseCanvasLetterSpacing(internal.state.letterSpacing, fontSize);
      if (fontSize === null || letterSpacingPx === null) {
        internal.record.textMetrics.unresolved += 1;
        if (internal.canvas?.nodeType === 1) {
          recordMeasurementRead(
            internal.canvas,
            'CanvasRenderingContext2D.measureText',
            { key: xpath(internal.canvas), box: null },
          );
        }
        noteNonFiniteLayoutAnswer(internal.canvas, 'CanvasRenderingContext2D.measureText');
        return new RecordingTextMetrics(CANVAS_TOKEN, NaN, NaN);
      }
      const widthValue = deterministicTextWidth(text, fontSize, letterSpacingPx);
      internal.record.textMetrics.deterministic += 1;
      if (
        internal.record.textMetrics.deterministic === 1
        && internal.canvas?.nodeType === 1
        && internal.canvas.isConnected
      ) {
        recordDeterministicMeasurement(internal.canvas, 'CanvasRenderingContext2D.measureText',
          rectFrom(0, 0, widthValue, fontSize * 1.2));
      }
      return new RecordingTextMetrics(CANVAS_TOKEN, widthValue, fontSize);
    }

    createLinearGradient(x0, y0, x1, y1) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'style', 'createLinearGradient');
      const nums = [x0, y0, x1, y1].map(Number);
      if (!nums.every(Number.isFinite)) {
        throw new window.TypeError("Failed to execute 'createLinearGradient': arguments must be finite.");
      }
      return new RecordingCanvasGradient(CANVAS_TOKEN, 'linear', nums);
    }
    createRadialGradient(x0, y0, r0, x1, y1, r1) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'style', 'createRadialGradient');
      const nums = [x0, y0, r0, x1, y1, r1].map(Number);
      if (!nums.every(Number.isFinite)) {
        throw new window.TypeError("Failed to execute 'createRadialGradient': arguments must be finite.");
      }
      if (nums[2] < 0 || nums[5] < 0) {
        throw new window.DOMException('The radius provided is negative.', 'IndexSizeError');
      }
      return new RecordingCanvasGradient(CANVAS_TOKEN, 'radial', nums);
    }
    createConicGradient(startAngle, x, y) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'style', 'createConicGradient');
      const nums = [startAngle, x, y].map(Number);
      if (!nums.every(Number.isFinite)) {
        throw new window.TypeError("Failed to execute 'createConicGradient': arguments must be finite.");
      }
      return new RecordingCanvasGradient(CANVAS_TOKEN, 'conic', nums);
    }
    createPattern(image, repetition = 'repeat') {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'style', 'createPattern');
      const rep = repetition === null ? 'repeat' : String(repetition);
      if (!CANVAS_PATTERN_REPETITIONS.has(rep)) {
        throw new window.DOMException(`The provided repetition '${rep}' is invalid.`, 'SyntaxError');
      }
      return image ? new RecordingCanvasPattern(CANVAS_TOKEN) : null;
    }

    drawImage() { recordCanvasCall(contextInternals.get(this).record, 'image', 'drawImage'); }
    createImageData(sw, sh) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'pixel', 'createImageData');
      if (sw && typeof sw === 'object' && 'width' in sw && 'height' in sw) {
        return new RecordingImageData(Math.abs(Math.trunc(Number(sw.width))), Math.abs(Math.trunc(Number(sw.height))));
      }
      return new RecordingImageData(Math.abs(Math.trunc(Number(sw))), Math.abs(Math.trunc(Number(sh))));
    }
    getImageData(sx, sy, sw, sh, settings) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'pixel', 'getImageData');
      if (![sx, sy, sw, sh].map(Number).every(Number.isFinite)) {
        throw new window.TypeError("Failed to execute 'getImageData': coordinates must be finite.");
      }
      const w = Math.abs(Math.trunc(Number(sw)));
      const h = Math.abs(Math.trunc(Number(sh)));
      const frame = internal.frame;
      if (w && h && (!frame || frame.failure || frame.painted)) internal.record.pixelReads++;
      return new RecordingImageData(w, h, settings);
    }
    putImageData() { recordCanvasCall(contextInternals.get(this).record, 'pixel', 'putImageData'); }

    getContextAttributes() {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'query', 'getContextAttributes');
      return { ...internal.attributes };
    }
    isContextLost() {
      recordCanvasCall(contextInternals.get(this).record, 'query', 'isContextLost');
      return false;
    }
  };
}

const CanvasRenderingContext2D = createRecordingContext2DClass('CanvasRenderingContext2D');
const OffscreenCanvasRenderingContext2D = createRecordingContext2DClass('OffscreenCanvasRenderingContext2D');
function installCanvasContexts() {
  if (state.canvasFrame === true) {
    observeCanvasCalls(CanvasRenderingContext2D.prototype, contextInternals);
    observeCanvasCalls(OffscreenCanvasRenderingContext2D.prototype, contextInternals);
  }
  define('CanvasRenderingContext2D', CanvasRenderingContext2D);
  define('OffscreenCanvasRenderingContext2D', OffscreenCanvasRenderingContext2D);
}
installCanvasContexts();

function acquireCanvasContext(canvas, contextId, options, kind, ContextCtor) {
  const record = ensureCanvasRecord(canvas, kind);
  const type = String(contextId);
  if (record.controlTransferred) {
    record.contextRequests.push({ type, supported: false });
    throw new window.DOMException(
      'Cannot get context from a canvas that has transferred its control to offscreen.',
      'InvalidStateError',
    );
  }
  if (type === '2d') {
    if (record.contextType === null) {
      record.contextType = '2d';
      record.context2d = new ContextCtor(CANVAS_TOKEN, canvas, record, options);
    }
    const supported = record.contextType === '2d';
    record.contextRequests.push({ type, supported });
    return supported ? record.context2d : null;
  }
  record.contextRequests.push({ type, supported: false });
  if (!record.unsupportedContextRequests.includes(type)) {
    record.unsupportedContextRequests.push(type);
  }
  return null;
}

function emptyCanvasDataUrl(canvas, type, record) {
  const requestedType = type === undefined ? 'image/png' : String(type).trim().toLowerCase();
  const normalizedType = 'image/png';
  recordCanvasExport(record, 'toDataURL', normalizedType, requestedType);
  const w = normalizeCanvasLength(canvas.width, 0);
  const h = normalizeCanvasLength(canvas.height, 0);
  if (w === 0 || h === 0) return 'data:,';
  return `data:${normalizedType};base64,${EMPTY_PNG_BASE64}`;
}

function emptyCanvasBlob(canvas, type, record, method) {
  const requestedType = type === undefined ? 'image/png' : String(type).trim().toLowerCase();
  const normalizedType = 'image/png';
  recordCanvasExport(record, method, normalizedType, requestedType);
  const w = normalizeCanvasLength(canvas.width, 0);
  const h = normalizeCanvasLength(canvas.height, 0);
  if (w === 0 || h === 0) return null;
  const BlobCtor = window.Blob ?? globalThis.Blob;
  return new BlobCtor([EMPTY_PNG_BYTES], { type: normalizedType });
}

const offscreenSizes = new WeakMap();
function installCanvasElements() {
  if (window.HTMLCanvasElement) {
    const canvasProto = window.HTMLCanvasElement.prototype;
    Object.defineProperty(canvasProto, 'getContext', {
      configurable: true,
      writable: true,
      value(kind, options) {
        return acquireCanvasContext(this, kind, options, 'html-canvas', CanvasRenderingContext2D);
      },
    });
    Object.defineProperty(canvasProto, 'toDataURL', {
      configurable: true,
      writable: true,
      value(type) {
        const record = ensureCanvasRecord(this, 'html-canvas');
        return emptyCanvasDataUrl(this, type, record);
      },
    });
    Object.defineProperty(canvasProto, 'toBlob', {
      configurable: true,
      writable: true,
      value(callback, type) {
        if (typeof callback !== 'function') {
          throw new window.TypeError("Failed to execute 'toBlob': callback must be a function.");
        }
        const record = ensureCanvasRecord(this, 'html-canvas');
        const blob = emptyCanvasBlob(this, type, record, 'toBlob');
        scheduleVirtual(() => callback(blob), 0, [], false);
      },
    });
    Object.defineProperty(canvasProto, 'transferControlToOffscreen', {
      configurable: true,
      writable: true,
      value() {
        const record = ensureCanvasRecord(this, 'html-canvas');
        if (record.contextType !== null || record.controlTransferred) {
          throw new window.DOMException(
            'Cannot transfer control from a canvas that has a rendering context or transferred control.',
            'InvalidStateError',
          );
        }
        const width = normalizeCanvasLength(this.width, 300);
        const height = normalizeCanvasLength(this.height, 150);
        const offscreen = new window.OffscreenCanvas(width, height);
        record.controlTransferred = true;
        return offscreen;
      },
    });
    for (const dim of ['width', 'height']) {
      const desc = Object.getOwnPropertyDescriptor(canvasProto, dim);
      if (desc?.get && desc?.set) {
        canvasSizeGetters[dim] = desc.get;
        Object.defineProperty(canvasProto, dim, {
          configurable: true,
          enumerable: desc.enumerable ?? true,
          get() { return desc.get.call(this); },
          set(value) {
            const record = canvasRecords.get(this);
            if (record?.controlTransferred) {
              throw new window.DOMException(
                'Cannot resize a canvas that has transferred its control to offscreen.',
                'InvalidStateError',
              );
            }
            desc.set.call(this, value);
            if (record?.context2d) resetCanvasContextBitmap(record.context2d);
          },
        });
      }
    }
  }
  if (!window.OffscreenCanvas) {
    define('OffscreenCanvas', class OffscreenCanvas {
      constructor(w, h) {
        offscreenSizes.set(this, {
          width: normalizeCanvasLength(w, 0),
          height: normalizeCanvasLength(h, 0),
        });
      }
      get [Symbol.toStringTag]() { return 'OffscreenCanvas'; }
      get width() { return offscreenSizes.get(this).width; }
      set width(value) {
        offscreenSizes.get(this).width = normalizeCanvasLength(value, 0);
        const record = canvasRecords.get(this);
        if (record?.context2d) resetCanvasContextBitmap(record.context2d);
      }
      get height() { return offscreenSizes.get(this).height; }
      set height(value) {
        offscreenSizes.get(this).height = normalizeCanvasLength(value, 0);
        const record = canvasRecords.get(this);
        if (record?.context2d) resetCanvasContextBitmap(record.context2d);
      }
      getContext(kind, options) {
        return acquireCanvasContext(this, kind, options, 'offscreen-canvas', OffscreenCanvasRenderingContext2D);
      }
      convertToBlob(options = {}) {
        const record = ensureCanvasRecord(this, 'offscreen-canvas');
        const blob = emptyCanvasBlob(this, options?.type, record, 'convertToBlob');
        if (!blob) {
          return window.Promise.reject(
            new window.DOMException('The canvas width or height is 0.', 'IndexSizeError'),
          );
        }
        return window.Promise.resolve(blob);
      }
      transferToImageBitmap() {
        const record = ensureCanvasRecord(this, 'offscreen-canvas');
        recordCanvasCall(record, 'image', 'transferToImageBitmap');
        contextInternals.get(record.context2d)?.frame?.reject('bitmap-transfer');
        return { width: this.width, height: this.height, close() {} };
      }
    });
  }
}
installCanvasElements();

function serializedCanvasEvidence(element) {
  const record = canvasRecords.get(element);
  const w = normalizeCanvasLength(element.width, 300);
  const h = normalizeCanvasLength(element.height, 150);
  const internal = contextInternals.get(record?.context2d);
  let evidence;
  if (record?.kind === 'html-canvas' && element.isConnected) {
    if (internal?.frame) {
      if (internal.dimensions?.takeRecords().length) internal.frame.reject('attribute-resize');
      const recorded = internal.frame.evidence(w, h);
      const blocked = canvasFrameBlockReason(record);
      evidence = recorded.frame && blocked ? { frameUnavailable: blocked } : recorded;
    } else {
      evidence = { frameUnavailable: canvasFrameBlockReason(record) ?? 'unresolved-read' };
    }
  }
  return {
    kind: record?.kind ?? 'html-canvas',
    connected: element.nodeType === 1 ? Boolean(element.isConnected) : false,
    status: 'unrenderable',
    ...(evidence?.frame ? {} : { reason: 'canvas drawing not rasterized' }),
    ...evidence,
    intrinsicSize: { width: w, height: h },
    contextType: record?.contextType ?? null,
    contextRequests: record ? [...record.contextRequests] : [],
    unsupportedContextRequests: record ? [...record.unsupportedContextRequests] : [],
    controlTransferred: Boolean(record?.controlTransferred),
    calls: record
      ? {
          total: record.callTotal,
          byKind: sortedCountMap(record.callsByKind),
          byMethod: sortedCountMap(record.callsByMethod),
        }
      : { total: 0, byKind: {}, byMethod: {} },
    exports: record ? [...record.exports] : [],
    textMetrics: record
      ? { ...record.textMetrics }
      : { deterministic: 0, unresolved: 0 },
  };
}

function collectCanvases() {
  const out = [];
  const seen = new WeakSet();
  for (const element of window.document.querySelectorAll('canvas')) {
    seen.add(element);
    out.push({
      xpath: xpath(element),
      ...serializedCanvasEvidence(element),
    });
  }
  for (const record of trackedCanvases) {
    if (seen.has(record.canvas)) continue;
    seen.add(record.canvas);
    out.push(serializedCanvasEvidence(record.canvas));
  }
  return out;
}
function pageScrollExtent(axis, size) {
  let extent = 0;
  for (const box of Object.values(layoutMeasurements.boxes)) {
    if (!box?.hidden && !box?.insideScrollport && Number.isFinite(box?.[axis]) && Number.isFinite(box?.[size])) {
      extent = Math.max(extent, box[axis] + box[size]);
    }
  }
  return extent;
}
function notifyViewportScroll() {
  // Callbacks can disconnect or resubscribe while this notification runs.
  // Newly registered targets have their own queued initial delivery.
  const pending = Array.from(intersectionObservers, observer => [observer, [...observer.observed]]);
  deliverIntersections(pending);
}
function setViewportScroll(x, y, mode = 'instant') {
  // A non-finite argument can itself be an unanswered geometry read.
  if (!Number.isFinite(x) || !Number.isFinite(y)) {
    unresolvedScrolls++;
    return;
  }
  const left = Math.max(0, x);
  const top = Math.max(0, y);
  // The sweep visits the initial position too. Visiting a checkpoint
  // alone must not start a listener, delayed task or new screen state.
  if (left === viewportScroll.x && top === viewportScroll.y) return;
  if (mode === 'smooth') {
    unresolvedScrolls++;
    return;
  }
  viewportScroll.x = left;
  viewportScroll.y = top;
  // CSSOM View: a viewport scroll fires `scroll` at the Document, bubbling to the Window,
  // so listeners on either observe the document as the event target.
  const outer = dispatchingViewportScroll;
  setDispatchingViewportScroll(true);
  try {
    window.document.dispatchEvent(new window.Event('scroll', { bubbles: true }));
  } finally {
    setDispatchingViewportScroll(outer);
  }
  notifyViewportScroll();
}
// Only move the viewport when the layout bridge can locate the target. A
// skipped scroll can affect later reads and event handlers, so retain it as
// separate uncertainty, not as a non-finite value returned to the client.
let unresolvedScrolls = 0;
function scrollDestination(start, size, current, extent, alignment) {
  const end = start + size;
  if (alignment === 'start') return start;
  if (alignment === 'end') return end - extent;
  if (alignment === 'center') return start + (size - extent) / 2;
  const before = start < current;
  const after = end > current + extent;
  if (before === after) return current;
  const alignStart = before ? size <= extent : size > extent;
  return alignStart ? start : end - extent;
}
function unsupportedScrollContext(target) {
  for (let el = target; el; el = el.parentElement) {
    const css = window.getComputedStyle(el);
    if (css.position === 'fixed' || css.position === 'sticky' ||
        (css.writingMode && css.writingMode !== 'horizontal-tb') || css.direction === 'rtl' || el.dir === 'rtl' ||
        css.scrollBehavior === 'smooth' || (css.scrollSnapType && css.scrollSnapType !== 'none') ||
        (css.transform && css.transform !== 'none')) return true;
    if (el !== target && [css.overflow, css.overflowX, css.overflowY]
      .some(value => value && value !== 'visible')) return true;
    for (const side of ['Top', 'Left', 'Bottom', 'Right']) {
      const inset = el === target ? css['scrollMargin' + side] : css['scrollPadding' + side];
      if (inset && inset !== 'auto' && inset !== '0px') return true;
    }
  }
  return false;
}
// CSSOM View §6. Element movement is local to the measured scroll container.
// Its descendants' layout boxes are still in unscrolled document coordinates.
const scrolledElements = new WeakSet();
const queuedElementScrolls = new WeakSet();
let hasElementScroll = false;
function noteElementScroll(element) {
  hasElementScroll = true;
  scrolledElements.add(element);
}
// A rectangle from the previous round is not a live measurement. Once a
// scroll succeeds, conservatively discard its evidence on any DOM or rule
// change. Even a sibling can affect layout through selectors or grid tracks.
let scrollEvidence = new WeakMap();
let scrollObserver;
function invalidateScrollEvidence() {
  scrollEvidence = new WeakMap();
}
function rememberScroll(element, found, left, top, bounds) {
  if (left === 0 && top === 0) {
    scrollEvidence.delete(element);
    return;
  }
  if (!scrollObserver) {
    scrollObserver = new window.MutationObserver(invalidateScrollEvidence);
    scrollObserver.observe(window.document, {
      subtree: true, attributes: true, childList: true, characterData: true,
    });
  } else if (scrollObserver.takeRecords().length) {
    invalidateScrollEvidence();
  }
  // A live check proves movement at this instant. Only the snapshot
  // writer also requires the final bounds to match those at the call.
  // A live flow reply measures this element in the current document. A
  // settled reply additionally needs an aligned replay occurrence.
  if (!found.flowRead && (layoutMeasurements.boxes[found.key] !== found.box ||
      (layoutMeasurements.lookups.length && !boxLookupsAligned))) {
    scrollEvidence.delete(element);
    return;
  }
  scrollEvidence.set(element, {
    path: found.key, styleRevision: scrollStyleRevision,
    offset: { left, top, maxLeft: bounds.left, maxTop: bounds.top },
  });
}
function currentScrollEvidence(element) {
  const evidence = scrollEvidence.get(element);
  if (!evidence) return undefined;
  if (scrollObserver.takeRecords().length) {
    invalidateScrollEvidence();
    return undefined;
  }
  const { path, styleRevision, offset } = evidence;
  if (styleRevision !== scrollStyleRevision || xpath(element) !== path ||
      element.scrollLeft !== offset.left || element.scrollTop !== offset.top) return undefined;
  return evidence;
}
function snapshotScroll(element) {
  const evidence = currentScrollEvidence(element);
  if (!evidence) return undefined;
  const { path, offset } = evidence;
  const bounds = localScrollBounds(element, layoutMeasurements.boxes[path]);
  if (bounds?.left !== offset.maxLeft || bounds?.top !== offset.maxTop) return undefined;
  return offset;
}
function elementScrollOffset(element) {
  let x = 0, y = 0;
  if (hasElementScroll) {
    for (let node = element.parentElement; node; node = node.parentElement) {
      if (!scrolledElements.has(node)) continue;
      // Out-of-flow and sticky descendants need containing-block or inset evidence.
      for (let child = element; child && child !== node; child = child.parentElement) {
        const position = window.getComputedStyle(child).position;
        if (position && position !== 'static' && position !== 'relative') return null;
      }
      x += node.scrollLeft;
      y += node.scrollTop;
    }
  }
  return { x, y };
}
function queueElementScroll(element) {
  if (queuedElementScrolls.has(element)) return;
  queuedElementScrolls.add(element);
  scheduleVirtual(() => {
    queuedElementScrolls.delete(element);
    element.dispatchEvent(new window.Event('scroll'));
  }, 0, [], false);
}
function localScrollBounds(element, box) {
  if (!box || element === window.document.documentElement || element === window.document.body ||
      !element.isConnected || element.ownerDocument !== window.document ||
      unsupportedScrollContext(element)) return null;
  const css = window.getComputedStyle(element);
  const [x, y = x] = css.overflow.split(/\s+/);
  const scrollable = value => ['hidden', 'auto', 'scroll'].includes(value);
  const ox = css.overflowX || x;
  const oy = css.overflowY || y;
  // A visible axis computes to auto when the other axis scrolls.
  const available = value => !value || value === 'visible' || scrollable(value);
  if ((!scrollable(ox) && !scrollable(oy)) || !available(ox) || !available(oy) ||
      css.flexDirection?.endsWith('reverse')) return null;
  const { scrollWidth, scrollHeight, clientWidth, clientHeight } = box;
  if (![scrollWidth, scrollHeight, clientWidth, clientHeight].every(n => Number.isFinite(n) && n >= 0) ||
      scrollWidth < clientWidth || scrollHeight < clientHeight) return null;
  return { left: scrollWidth - clientWidth, top: scrollHeight - clientHeight };
}
function installElementScrolling() {
  for (const api of ['scroll', 'scrollTo', 'scrollBy']) {
    if (api in window.Element.prototype) continue;
    Object.defineProperty(window.Element.prototype, api, {
      configurable: true, enumerable: true, writable: true,
      value: function (...args) {
        return new window.Promise(resolve => {
          if (!(this instanceof window.Element)) throw new window.TypeError('Illegal invocation');
          const options = args.length >= 2 ? { left: args[0], top: args[1] } : args[0] ?? {};
          if (typeof options !== 'object' && typeof options !== 'function') {
            throw new window.TypeError('Invalid scroll options');
          }
          const rawBehavior = options.behavior;
          const behavior = rawBehavior === undefined ? 'auto' : String(rawBehavior);
          if (!['auto', 'instant', 'smooth'].includes(behavior)) {
            throw new window.TypeError('Invalid scroll behavior');
          }
          let needsOffset = api === 'scrollBy';
          const coordinate = (value, current) => {
            if (value === undefined && args.length < 2) {
              needsOffset = true;
              return current;
            }
            return (api === 'scrollBy' ? current : 0) + (+value);
          };
          const left = coordinate(options.left, this.scrollLeft);
          const top = coordinate(options.top, this.scrollTop);
          const found = measurementBoxFor(this);
          // Current bounds cannot reconstruct a prior offset after a resize.
          const staleOffset = found.flowRead && needsOffset && (this.scrollLeft || this.scrollTop) &&
            !currentScrollEvidence(this);
          const bounds = staleOffset ? null : localScrollBounds(this, found.box);
          // A non-finite input can itself be an unproven metric from the bridge.
          if (!bounds || behavior === 'smooth' || !Number.isFinite(left) || !Number.isFinite(top)) {
            scrollEvidence.delete(this);
            unresolvedScrolls++;
            recordMeasurementRead(this, api, { ...found, box: null });
            return;
          }
          const x = Math.max(0, Math.min(left, bounds.left));
          const y = Math.max(0, Math.min(top, bounds.top));
          recordMeasurementRead(this, api, found, { left: x, top: y });
          if (x !== this.scrollLeft || y !== this.scrollTop) {
            this.scrollLeft = x;
            this.scrollTop = y;
            noteElementScroll(this);
            rememberScroll(this, found, x, y, bounds);
            queueElementScroll(this);
            notifyViewportScroll();
          }
          resolve(Object.assign(new window.Object(), { interrupted: false }));
        });
      },
    });
  }
  if (!('scrollIntoView' in window.Element.prototype)) {
    Object.defineProperty(window.Element.prototype, 'scrollIntoView', {
      configurable: true, enumerable: true, writable: true,
      value: function scrollIntoView(options = true) {
        return new window.Promise((resolve, reject) => {
          if (!(this instanceof window.Element)) {
            reject(new window.TypeError('Illegal invocation'));
            return;
          }
          const dict = options !== null && (typeof options === 'object' || typeof options === 'function');
          const values = dict ? options : { block: options || options === null ? 'start' : 'end' };
          const option = (key, fallback) => {
            const value = values[key];
            if (value === undefined) return fallback;
            if (typeof value === 'symbol') throw new window.TypeError('Invalid scrollIntoView option');
            return String(value);
          };
          const behavior = option('behavior', 'auto');
          const block = option('block', 'start');
          const container = option('container', 'all');
          const inline = option('inline', 'nearest');
          const alignments = ['start', 'center', 'end', 'nearest'];
          if (!alignments.includes(block) || !alignments.includes(inline) ||
              !['all', 'nearest'].includes(container) || !['instant', 'auto', 'smooth'].includes(behavior)) {
            reject(new window.TypeError('Invalid scrollIntoView option'));
            return;
          }
          const done = () => resolve(Object.assign(new window.Object(), { interrupted: false }));
          if (!this.isConnected || this.ownerDocument !== window.document) return done();
          const found = measurementBoxFor(this);
          const box = found.box;
          if (box?.hidden) return done();
          if (!box || behavior === 'smooth' || unsupportedScrollContext(this)) {
            for (let parent = this.parentElement; parent; parent = parent.parentElement) {
              scrollEvidence.delete(parent);
            }
            unresolvedScrolls++;
            recordMeasurementRead(this, 'scrollIntoView', { ...found, box: null });
            // Like an unanswered request, do not signal completion of an unproven operation.
            return;
          }
          const x = scrollDestination(box.x, box.width, viewportScroll.x, width, inline);
          const y = scrollDestination(box.y, box.height, viewportScroll.y, height, block);
          const left = Math.max(0, Math.min(x, pageScrollExtent('x', 'width') - width));
          const top = Math.max(0, Math.min(y, pageScrollExtent('y', 'height') - height));
          recordMeasurementRead(this, 'scrollIntoView', found, { left, top });
          if (left !== viewportScroll.x || top !== viewportScroll.y) setViewportScroll(left, top);
          done();
        });
      },
    });
  }
}
installElementScrolling();
function installViewportScrolling() {
  define('scrollTo', (...args) => {
    const pair = args.length >= 2;
    const options = pair ? { left: args[0], top: args[1] } : args[0] ?? {};
    if (typeof options !== 'object' && typeof options !== 'function') {
      throw new window.TypeError('Invalid scroll options');
    }
    const behavior = options.behavior;
    const mode = behavior === undefined ? 'auto' : String(behavior);
    if (!['auto', 'instant', 'smooth'].includes(mode)) throw new window.TypeError('Invalid scroll behavior');
    const coordinate = value => !pair && value === undefined ? undefined : +value;
    const left = coordinate(options.left) ?? viewportScroll.x;
    const top = coordinate(options.top) ?? viewportScroll.y;
    setViewportScroll(left, top, mode);
  });
  Object.defineProperty(window, 'scrollX', { configurable: true, get: () => viewportScroll.x });
  Object.defineProperty(window, 'scrollY', { configurable: true, get: () => viewportScroll.y });
  Object.defineProperty(window, 'pageXOffset', { configurable: true, get: () => viewportScroll.x });
  Object.defineProperty(window, 'pageYOffset', { configurable: true, get: () => viewportScroll.y });
}
installViewportScrolling();
function sweepViewportTo(y) {
  setSweepScrollDispatch(true);
  try {
    setViewportScroll(0, y);
  } finally {
    setSweepScrollDispatch(false);
  }
}
async function scrollViewportThrough() {
  if (!intersectionObservers.size) return { scrolled: false, positions: 0, scrollHeight: 0 };
  // Late timers can make the final document lose the boxes that caused
  // those timers. Plan the sweep from the pre-scroll document instead.
  const root = window.document.documentElement;
  const checkpoint = liveResizeEnabled && movedIntersections.size && root
    ? currentRectangle(root, xpath(root), 'extent') : null;
  const scrollHeight = checkpoint ?? pageScrollExtent('y', 'height');
  const maximum = Math.max(0, scrollHeight - height);
  if (maximum <= 0) return { scrolled: false, positions: 0, scrollHeight };
  const step = Math.max(200, Math.floor(height / 2));
  let positions = 0;
  for (let y = 0; y < maximum; y += step) {
    sweepViewportTo(y);
    positions += 1;
    await drainVirtualTimers(64);
    await hostTaskBoundary();
  }
  sweepViewportTo(maximum);
  positions += 1;
  await drainVirtualTimers(64);
  await hostTaskBoundary();
  sweepViewportTo(0);
  await drainVirtualTimers(64);
  await hostTaskBoundary();
  return { scrolled: true, positions, scrollHeight };
}
reportAbsentWindowApi('getComputedStyle');

function storageValues(area) {
  return state.environment?.[area] ?? state[area] ?? (area === 'storage' ? state.environment?.storage ?? {} : {});
}
function seedStorage() {
  for (const [key, value] of Object.entries(storageValues('storage'))) {
    window.localStorage.setItem(key, String(value));
  }
  for (const [key, value] of Object.entries(storageValues('sessionStorage'))) {
    window.sessionStorage.setItem(key, String(value));
  }
  for (const [name, value] of Object.entries(state.environment?.cookies ?? state.cookies ?? {})) {
    window.document.cookie = `${name}=${String(value)}; path=/`;
  }
}
seedStorage();

function instrumentedStorageArea(area, backing) {
  const standardProperties = new Set(['constructor', 'key', 'getItem', 'setItem', 'removeItem', 'clear', 'length']);
  return new Proxy(backing, {
    get(target, property) {
      if (property === 'getItem') {
        return function getItem(key) {
          const value = target.getItem(key);
          recordRuntimeStorageRead(area, String(key), value);
          return value;
        };
      }
      const value = Reflect.get(target, property, target);
      if (typeof value === 'function') return value.bind(target);
      if (typeof property === 'string' && !standardProperties.has(property)) {
        recordRuntimeStorageRead(area, property, value);
      }
      return value;
    },
    set(target, property, value) {
      if (typeof property === 'string' && !standardProperties.has(property)) {
        target.setItem(property, String(value));
        return true;
      }
      return Reflect.set(target, property, value);
    },
    deleteProperty(target, property) {
      if (typeof property === 'string' && !standardProperties.has(property)) {
        target.removeItem(property);
        return true;
      }
      return Reflect.deleteProperty(target, property);
    },
  });
}
function installStorageReads() {
  for (const [property, area] of [['localStorage', 'localStorage'], ['sessionStorage', 'sessionStorage']]) {
    const descriptor = Object.getOwnPropertyDescriptor(window, property);
    if (!descriptor?.configurable || typeof descriptor.get !== 'function') continue;
    const backing = descriptor.get.call(window);
    const instrumented = instrumentedStorageArea(area, backing);
    Object.defineProperty(window, property, {
      configurable: true,
      enumerable: descriptor.enumerable,
      get() {
        return instrumented;
      },
    });
  }
  const cookieDescriptor = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(window.document), 'cookie');
  if (cookieDescriptor?.configurable && typeof cookieDescriptor.get === 'function') {
    Object.defineProperty(Object.getPrototypeOf(window.document), 'cookie', {
      ...cookieDescriptor,
      get() {
        const value = cookieDescriptor.get.call(this);
        recordRuntimeStorageRead('cookie', null, value);
        return value;
      },
    });
  }
}
installStorageReads();
function installNavigatorState() {
  if (typeof state.environment?.navigatorOnLine === "boolean") {
    Object.defineProperty(window.navigator, "onLine", { value: state.environment.navigatorOnLine, configurable: true });
  }
  if (state.environment?.language) {
    Object.defineProperty(window.navigator, 'language', { value: state.environment.language, configurable: true });
    Object.defineProperty(window.navigator, 'languages', { value: [state.environment.language], configurable: true });
  }
}
installNavigatorState();


// Runtime provenance evidence. Only the first artifact frame is retained; full creation
// stacks are transient evidence inputs, never a per-element live copy.
const elementProvenance = new WeakMap();
const shellElements = new WeakSet();
// DOM object identity survives moves and sibling removals. A clone with the
// same markup has no entry. Index each sibling list once, before app code runs.
const shippedPaths = new WeakMap();
function indexShippedElements() {
  {
    const siblingCounts = new WeakMap();
    for (const element of window.document.querySelectorAll('*')) {
      shellElements.add(element);
      if (!documentScriptsMode) continue;
      const parent = element.parentNode;
      let counts = siblingCounts.get(parent);
      if (!counts) siblingCounts.set(parent, counts = new Map());
      const tag = element.localName;
      const index = (counts.get(tag) ?? 0) + 1;
      counts.set(tag, index);
      shippedPaths.set(element, (shippedPaths.get(parent) ?? '') + '/' + tag + '[' + index + ']');
    }
  }
}
indexShippedElements();
function captureGeneratedFrame() {
  const previousPrepareStackTrace = Error.prepareStackTrace;
  const holder = {};
  try {
    Error.prepareStackTrace = (_error, frames) => frames;
    Error.captureStackTrace(holder, captureGeneratedFrame);
  } finally {
    Error.prepareStackTrace = previousPrepareStackTrace;
  }
  if (Array.isArray(holder.stack)) {
    for (const frame of holder.stack) {
      try {
        const fileName = frame.getFileName?.();
        const line = frame.getLineNumber?.();
        const column = frame.getColumnNumber?.();
        if (typeof fileName !== 'string' || typeof line !== 'number' || typeof column !== 'number') continue;
        const file = fileURLToPath(fileName);
        if (insideRoot(file)) return { file, line, column };
      } catch { /* a cross-realm or native frame is not artifact evidence */ }
    }
    return null;
  }
  return firstArtifactFrame(holder.stack);
}
function installCreationProvenance() {
  for (const name of ['createElement', 'createElementNS']) {
    const original = window.document[name].bind(window.document);
    window.document[name] = function createWithProvenance(...args) {
      const element = original(...args);
      elementProvenance.set(element, { mechanism: name, generated: captureGeneratedFrame() });
      return element;
    };
  }
  if (window.Node?.prototype?.cloneNode) {
    const originalClone = window.Node.prototype.cloneNode;
    Object.defineProperty(window.Node.prototype, 'cloneNode', {
      configurable: true,
      writable: true,
      value(deep = false) {
        const clone = originalClone.call(this, deep);
        if (clone?.nodeType === 1) {
          elementProvenance.set(clone, {
            mechanism: 'cloneNode',
            inheritedFrom: xpath(this),
            generated: captureGeneratedFrame(),
          });
        }
        return clone;
      },
    });
  }
}
installCreationProvenance();

const sourceMapCache = new Map();
const BASE64_CHARS = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';
const VLQ_SHIFTS = BASE64_CHARS.split('').reduce((out, char, index) => {
  out.set(char, index);
  return out;
}, new Map());
function decodeVlq(text, position, end) {
  let result = 0;
  let shift = 0;
  let continuation = true;
  while (continuation && position.index < end) {
    const digit = VLQ_SHIFTS.get(text[position.index++]);
    if (digit === undefined) throw new Error('invalid source-map VLQ digit');
    continuation = Boolean(digit & 32);
    result += (digit & 31) << shift;
    shift += 5;
  }
  const negative = result & 1;
  result >>= 1;
  return negative ? -result : result;
}
// Minified bundles can have millions of segments on the same generated line.
// Store four numbers per segment, without splitting the row into strings or
// allocating a growing JS array for every entry. NaN marks an unmapped span.
const mappingStride = 4;
function decodeMappings(mappings) {
  const lines = [];
  let source = 0;
  let originalLine = 0;
  let originalColumn = 0;
  const position = { index: 0 };
  for (const lineText of mappings.split(';')) {
    let generatedColumn = 0;
    if (!lineText) {
      lines.push(null);
      continue;
    }
    let count = 1;
    for (let i = 0; i < lineText.length; i++) {
      if (lineText[i] === ',') count++;
    }
    const line = new Float64Array(count * mappingStride);
    position.index = 0;
    for (let i = 0; i < line.length; i += mappingStride) {
      const comma = lineText.indexOf(',', position.index);
      const end = comma < 0 ? lineText.length : comma;
      generatedColumn += decodeVlq(lineText, position, end);
      line[i] = generatedColumn;
      if (position.index < end) {
        source += decodeVlq(lineText, position, end);
        originalLine += decodeVlq(lineText, position, end);
        originalColumn += decodeVlq(lineText, position, end);
        line[i + 1] = source;
        line[i + 2] = originalLine;
        line[i + 3] = originalColumn;
      } else {
        line[i + 1] = NaN;
      }
      position.index = end + 1; // Skip the optional name field.
    }
    lines.push(line);
  }
  return lines;
}
function normalizeMappedSource(sourceRoot, source, mapFile) {
  let text = String(source ?? '');
  const rootText = String(sourceRoot ?? '');
  if (/^[a-z][a-z0-9+.-]*:\/\//i.test(text)) {
    try {
      const url = new URL(text);
      if (url.protocol === 'file:') return fileURLToPath(url);
      text = decodeURIComponent(url.pathname || text);
    } catch {
      text = text.replace(/^[a-z][a-z0-9+.-]*:\/\//i, '');
    }
  }
  if (rootText && !rootText.endsWith('/') && /^[^/]/.test(text) && !rootText.endsWith(':')) {
    text = `/${text}`;
  }
  const combined = rootText && !/^[a-z][a-z0-9+.-]*:/i.test(text)
    ? `${rootText}${text}`
    : text;
  const cleaned = combined
    .replace(/^webpack:\/\/\/(?:\.\/)?/, '')
    .replace(/^webpack:\/\/(?:\.\/)?/, '')
    .replace(/^vite:\/\/(?:\.\/)?/, '')
    .replace(/^\.\//, '');
  const candidates = [];
  if (cleaned.startsWith('/')) candidates.push(path.normalize(cleaned));
  candidates.push(path.resolve(path.dirname(mapFile), cleaned));
  if (projectRoot) {
    candidates.push(path.resolve(projectRoot, cleaned.replace(/^\/+/, '')));
    const sourceIndex = cleaned.indexOf('/src/');
    if (sourceIndex >= 0) candidates.push(path.resolve(projectRoot, cleaned.slice(sourceIndex + 1)));
  }
  for (const candidate of candidates) {
    if (existsSync(candidate)) return path.normalize(candidate);
  }
  return path.normalize(candidates[0] ?? cleaned);
}
function loadSourceMap(file) {
  const key = path.normalize(file);
  if (sourceMapCache.has(key)) return sourceMapCache.get(key);
  let decoded = null;
  try {
    const source = readArtifact(key, 'utf8');
    const match = /\/\/# sourceMappingURL=([^\s]+)\s*$/.exec(source) ?? /\/\*# sourceMappingURL=([^*]+)\*\/\s*$/.exec(source);
    let mapFile = `${key}.map`;
    let mapText = null;
    if (match) {
      const target = match[1];
      if (target.startsWith('data:')) {
        const comma = target.indexOf(',');
        const metadata = target.slice(0, comma);
        const body = target.slice(comma + 1);
        mapText = metadata.includes(';base64') ? Buffer.from(body, 'base64').toString('utf8') : decodeURIComponent(body);
      } else {
        const resolved = path.resolve(path.dirname(key), decodeURIComponent(target));
        if (insideRoot(resolved) && existsSync(resolved)) {
          mapFile = resolved;
          mapText = readArtifact(resolved, 'utf8');
        }
      }
    } else if (insideRoot(mapFile) && existsSync(mapFile)) {
      mapText = readArtifact(mapFile, 'utf8');
    }
    if (mapText) {
      const map = JSON.parse(mapText);
      if (typeof map.mappings === 'string' && Array.isArray(map.sources)) {
        decoded = {
          lines: decodeMappings(map.mappings),
          sources: map.sources.map((sourceName) => normalizeMappedSource(map.sourceRoot ?? '', sourceName, mapFile)),
        };
      }
    }
  } catch {
    decoded = null;
  }
  sourceMapCache.set(key, decoded);
  return decoded;
}
function lookupOriginal(file, line, column) {
  const map = loadSourceMap(file);
  const row = map?.lines?.[Math.max(0, line - 1)];
  if (!row?.length) return null;
  const generatedColumn = Math.max(0, column - 1);
  let low = 0;
  let high = row.length / mappingStride - 1;
  let answer = -1;
  while (low <= high) {
    const middle = (low + high) >> 1;
    if (row[middle * mappingStride] <= generatedColumn) {
      answer = middle;
      low = middle + 1;
    } else {
      high = middle - 1;
    }
  }
  const offset = Math.max(0, answer) * mappingStride;
  const source = row[offset + 1];
  if (Number.isNaN(source)) return null;
  return {
    file: map.sources[source],
    line: row[offset + 2] + 1,
    column: row[offset + 3] + 1,
  };
}
function firstArtifactFrame(stack) {
  for (const line of String(stack ?? '').split('\n')) {
    const match = /(file:\/\/[^\s)]+):(\d+):(\d+)/.exec(line);
    if (!match) continue;
    let file;
    try {
      file = fileURLToPath(match[1]);
    } catch {
      continue;
    }
    if (!insideRoot(file)) continue;
    return { file, line: Number(match[2]), column: Number(match[3]) };
  }
  return null;
}
function markerEvidence(element) {
  for (const name of ['data-dui-component', 'data-component', 'data-source']) {
    if (element.hasAttribute?.(name)) {
      return { attribute: name, value: element.getAttribute(name), distance: 0 };
    }
  }
  let depth = 0;
  let current = element.parentElement;
  while (current && depth < 8) {
    depth += 1;
    for (const name of ['data-dui-component', 'data-component', 'data-source']) {
      if (current.hasAttribute?.(name)) {
        return { attribute: name, value: current.getAttribute(name), distance: depth };
      }
    }
    current = current.parentElement;
  }
  return null;
}
function provenanceFor(element) {
  const marker = markerEvidence(element);
  const created = elementProvenance.get(element);
  const generated = created?.generated ?? null;
  const original = generated ? lookupOriginal(generated.file, generated.line, generated.column) : null;
  if (shellElements.has(element)) {
    if (marker) {
      return {
        label: 'component-marker',
        confidence: marker.distance === 0 ? 'high' : 'medium',
        marker,
        detail: path.resolve(htmlPath),
      };
    }
    return {
      label: documentScriptsMode ? 'static-html-document' : 'html-shell',
      confidence: 'high',
      detail: path.resolve(htmlPath),
    };
  }
  if (original && marker) {
    return {
      label: 'source-map+component-marker',
      confidence: 'high',
      generated,
      original,
      marker,
    };
  }
  if (original) {
    return { label: 'source-map', confidence: 'high', generated, original };
  }
  if (marker) {
    return {
      label: 'component-marker',
      confidence: marker.distance === 0 ? 'high' : 'medium',
      marker,
      ...(generated ? { generated } : {}),
    };
  }
  if (generated) {
    return { label: 'generated-module', confidence: 'medium', generated };
  }
  if (created) return { label: 'runtime-created', confidence: 'low', mechanism: created.mechanism };
  return { label: 'unmapped-runtime', confidence: 'none' };
}

// The content type this executor's resource loader serves a local file with, from the
// data table. `null` means the loader has no type for it: the response carries no
// content type, and decisions that depend on one stay unknown.
function servedContentType(file) {
  const extension = path.extname(file).toLowerCase();
  const table = servedContentTypeTable.extensions ?? {};
  return extension && Object.prototype.hasOwnProperty.call(table, extension) ? table[extension] : null;
}
// The HTML parser's document mode for a document, or null when jsdom does not expose it.
function documentParsingMode(document) {
  try {
    const mode = idlUtils.implForWrapper(document)?._mode;
    return mode === 'quirks' || mode === 'limited-quirks' || mode === 'no-quirks' ? mode : null;
  } catch {
    return null;
  }
}
// jsdom only fetches on behalf of a `link` (an external stylesheet) or a `style` (its
// imports) when it fetches a stylesheet.
function stylesheetFetchOwner(element) {
  return element?.localName === 'link' || element?.localName === 'style';
}
// HTML "process the linked resource" for a stylesheet: a response whose Content-Type is
// not text/css is refused, unless the document is in quirks mode and the response is
// same-origin (every file this loader serves is). A refused sheet contributes no rules and
// its link fires `error`.
function stylesheetResponseDecision(file, href, document) {
  const type = servedContentType(file);
  if (type === null) {
    return {
      outcome: 'unknown',
      reason: `stylesheet ${href} is served from ${path.basename(file)} without a known content type, so whether a browser applies it is unproven`,
    };
  }
  if (mimeEssence(type) === 'text/css') return { outcome: 'accepted', contentType: type };
  const mode = documentParsingMode(document);
  if (mode === 'quirks') return { outcome: 'accepted', contentType: type };
  if (mode === null) {
    return {
      outcome: 'unknown',
      contentType: type,
      reason: `stylesheet ${href} is served as ${type} and the document's compat mode is unknown, so whether a browser applies it is unproven`,
    };
  }
  return {
    outcome: 'refused',
    contentType: type,
    reason: `stylesheet ${href} is served as ${type}, not text/css; a ${mode} document refuses it, so it contributes no rules and its link fires error`,
  };
}
// The remote stylesheet input for a URL (fragment removed), or undefined.
function remoteResourceEntry(urlText) {
  let href;
  try {
    const url = new URL(urlText, baseUrl);
    url.hash = '';
    href = url.href;
  } catch {
    return undefined;
  }
  return Object.prototype.hasOwnProperty.call(remoteResources, href) ? remoteResources[href] : undefined;
}

function documentBaseUrl() {
  return windowForResources?.document?.baseURI || baseUrl;
}
function absoluteRequestUrl(urlText) {
  try {
    const url = new URL(String(urlText), documentBaseUrl());
    url.hash = '';
    return url.href;
  } catch {
    return null;
  }
}
function executedOrigin() {
  try { return new URL(windowForResources.location?.href ?? baseUrl).origin; } catch { return new URL(baseUrl).origin; }
}
function crossOriginUrl(urlText) {
  try { return new URL(urlText).origin !== executedOrigin(); } catch { return false; }
}
// Only the presence of author headers matters for fixed-request replay.
// Normalize HeadersInit once, including tuple lists and cross-realm iterables.
// An unreadable list cannot prove an ordinary, header-free GET.
function hasAuthorHeaders(input, init) {
  try {
    const override = init?.headers;
    const headers = override === undefined ? input?.headers : override;
    return headers != null && !new globalThis.Headers(headers).keys().next().done;
  } catch {
    return true;
  }
}
const REQUEST_BODY_TEXT_LIMIT = 1_048_576;
function requestBodyText(body) {
  if (body === undefined || body === null) return { status: 'absent' };
  let bytes = null;
  let text = null;
  if (typeof body === 'string') {
    bytes = Buffer.byteLength(body);
    text = body;
  } else if (body instanceof ArrayBuffer) {
    bytes = body.byteLength;
    if (bytes <= REQUEST_BODY_TEXT_LIMIT) text = new TextDecoder().decode(body);
  } else if (ArrayBuffer.isView(body)) {
    bytes = body.byteLength;
    if (bytes <= REQUEST_BODY_TEXT_LIMIT) {
      text = new TextDecoder().decode(new Uint8Array(body.buffer, body.byteOffset, body.byteLength));
    }
  } else {
    return { status: 'unsupported-body' };
  }
  if (bytes > REQUEST_BODY_TEXT_LIMIT) return { status: 'body-over-limit' };
  return { status: 'text', text };
}
function graphqlRequestEvidence(bodyEvidence) {
  if (bodyEvidence.status === 'absent') return {};
  if (bodyEvidence.status !== 'text') return { graphqlBody: bodyEvidence.status };
  let parsed;
  try {
    parsed = JSON.parse(bodyEvidence.text);
  } catch {
    return { graphqlBody: 'invalid-json' };
  }
  if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) return { graphqlBody: 'not-an-object' };
  if (!Object.prototype.hasOwnProperty.call(parsed, 'query')) return { graphqlBody: 'query-missing' };
  if (typeof parsed.query !== 'string') return { graphqlBody: 'query-not-a-string' };
  let operationName = null;
  if (Object.prototype.hasOwnProperty.call(parsed, 'operationName') && parsed.operationName !== null) {
    if (typeof parsed.operationName !== 'string') return { graphqlBody: 'operationName-not-a-string' };
    operationName = parsed.operationName;
  }
  for (const optional of ['variables', 'extensions']) {
    if (!Object.prototype.hasOwnProperty.call(parsed, optional) || parsed[optional] === null) continue;
    const value = parsed[optional];
    if (!value || typeof value !== 'object' || Array.isArray(value)) return { graphqlBody: `${optional}-not-an-object` };
  }
  return { graphql: { query: parsed.query, operationName } };
}
// GraphQL over HTTP carries the document in the URL query string of a GET
// request, never in a body. `variables` and `extensions` are JSON-encoded there.
function graphqlUrlEvidence(urlText) {
  let url;
  try {
    url = new URL(urlText);
  } catch {
    return {};
  }
  if (!url.searchParams.has('query')) return {};
  for (const name of ['query', 'operationName', 'variables', 'extensions']) {
    if (url.searchParams.getAll(name).length > 1) return { graphqlBody: `duplicate-${name}-parameter` };
  }
  for (const optional of ['variables', 'extensions']) {
    const encoded = url.searchParams.get(optional);
    if (encoded === null || encoded === '') continue;
    let value;
    try {
      value = JSON.parse(encoded);
    } catch {
      return { graphqlBody: `${optional}-not-json` };
    }
    if (!value || typeof value !== 'object' || Array.isArray(value)) return { graphqlBody: `${optional}-not-an-object` };
  }
  const operationName = url.searchParams.get('operationName');
  return {
    graphql: {
      query: url.searchParams.get('query') ?? '',
      operationName: operationName || null,
    },
  };
}
function graphqlEvidenceFor(method, urlText, bodyEvidence) {
  if (method === 'GET') return graphqlUrlEvidence(urlText);
  return graphqlRequestEvidence(bodyEvidence);
}
async function fetchRequestFacts(input, init, urlText) {
  const hasOwnBody = init && Object.prototype.hasOwnProperty.call(init, 'body');
  let body = hasOwnBody ? init.body : input?.body;
  let bodyEvidence = requestBodyText(body);
  if (bodyEvidence.status === 'unsupported-body' && !hasOwnBody && typeof input?.clone === 'function') {
    try {
      body = await input.clone().text();
      bodyEvidence = requestBodyText(body);
    } catch {
      bodyEvidence = { status: 'unsupported-body' };
    }
  }
  const method = String(init?.method ?? input?.method ?? 'GET').toUpperCase();
  const mode = String(init?.mode ?? input?.mode ?? 'cors');
  const credentials = String(init?.credentials ?? input?.credentials ?? 'same-origin');
  return {
    method,
    mode,
    credentials,
    hasAuthorHeaders: hasAuthorHeaders(input, init),
    hasBody: body !== undefined && body !== null,
    explicitCredentials: credentials === 'include',
    ...graphqlEvidenceFor(method, urlText, bodyEvidence),
  };
}
function elementRequestFacts(element, initiator) {
  const crossorigin = element.getAttribute?.('crossorigin');
  if (crossorigin !== null && crossorigin !== undefined) {
    const useCredentials = crossorigin.toLowerCase() === 'use-credentials';
    return {
      initiator,
      method: 'GET',
      mode: 'cors',
      credentials: useCredentials ? 'include' : 'same-origin',
      headers: [],
      hasBody: false,
      explicitCredentials: useCredentials,
    };
  }
  return {
    initiator,
    method: 'GET',
    mode: 'no-cors',
    credentials: 'include',
    headers: [],
    hasBody: false,
    explicitCredentials: false,
  };
}
// Never resolve embedded credentials to a public file or copy them to the
// request ledger. A failed request has no candidate for the host to replay.
function credentialedRequest(type, absolute) {
  const url = new URL(absolute);
  if (!url.username && !url.password) return false;
  network.failed.push({ type, url: url.origin, reason: 'URL credentials are unsupported' });
  return true;
}
function incompatibleRequestReason(fact) {
  if (fact.method !== 'GET') return 'the request method is not GET';
  if (fact.hasBody) return 'the request carries a body';
  if (fact.hasAuthorHeaders) return 'the request sets author headers or its headers could not be read';
  return null;
}
function ineligibleRemoteRequestReason(fact, urlText) {
  let url;
  try { url = new URL(urlText); } catch { return 'the request URL is invalid'; }
  if (url.protocol !== 'http:' && url.protocol !== 'https:') return 'the request URL is not http(s)';
  const incompatible = incompatibleRequestReason(fact);
  if (incompatible) return incompatible;
  if (url.origin === executedOrigin()) return 'the request is same-origin to the executed document';
  if (fact.credentials === 'include' && fact.explicitCredentials !== false) return 'the request would carry credentials';
  return null;
}
// A static build serves same-origin files. withCredentials does not change
// that request. Never use a directory, or count a failed read as an answer.
function localRequestFile(absolute, fact) {
  if (incompatibleRequestReason(fact)) return null;
  try {
    const file = resolveLocal(absolute);
    return file && statSync(file).isFile() ? file : null;
  } catch {
    return null;
  }
}
function pendingRemoteRequest(type, url, fact, reason) {
  network.pending.push({
    url,
    type,
    method: fact.method,
    mode: fact.mode,
    credentials: fact.credentials,
    hasAuthorHeaders: fact.hasAuthorHeaders,
    hasBody: fact.hasBody,
    explicitCredentials: fact.explicitCredentials,
    init: { method: fact.method },
    ...(fact.graphql ? { graphql: fact.graphql } : {}),
    ...(fact.graphqlBody ? { graphqlBody: fact.graphqlBody } : {}),
    ...(reason ? { reason } : {}),
  });
}
function defineResponseFacts(response, facts) {
  for (const [name, value] of Object.entries(facts)) {
    Object.defineProperty(response, name, { value, configurable: true, enumerable: true });
  }
  return response;
}
function opaqueResponse() {
  const response = new globalThis.Response(null, { status: 200 });
  return defineResponseFacts(response, {
    type: 'opaque',
    url: '',
    status: 0,
    statusText: '',
    ok: false,
    redirected: false,
    headers: new globalThis.Headers(),
  });
}
function remoteScriptResponse(entry, url) {
  const bytes = remoteBodyBytes(entry) ?? Buffer.alloc(0);
  const headers = {};
  if (typeof entry.contentType === 'string') headers['content-type'] = entry.contentType;
  const finalUrl = typeof entry.finalUrl === 'string' ? entry.finalUrl : url;
  const response = withResponseUrl(
    new globalThis.Response(bytes, { status: 200, headers }),
    finalUrl,
  );
  return defineResponseFacts(response, {
    type: 'cors',
    redirected: finalUrl !== url,
  });
}
function resolveLocal(urlText, exactRoot = false) {
  let url;
  const documentBase = windowForResources?.document?.baseURI || baseUrl;
  try { url = new URL(urlText, documentBase); } catch { return null; }
  if (assetPrefix) return mountedAsset(url);
  if (url.protocol === "file:") {
    try {
      const direct = fileURLToPath(url);
      if (insideRoot(direct) && existsSync(direct)) return realpathSync(direct);
    } catch { return null; }
    return null;
  }
  if (url.origin !== new URL(baseUrl).origin) return null;
  let pathname;
  try { pathname = decodeURIComponent(url.pathname); } catch { return null; }
  if (pathname.includes('\0')) return null;
  const relative = pathname.replace(/^\/+/, '');
  const candidates = [path.join(root, relative)];
  if (!exactRoot) candidates.push(path.join(root, 'dist', relative));
  for (const candidate of candidates) {
    const normalized = path.normalize(candidate);
    if (!insideRoot(normalized)) continue;
    if (existsSync(normalized) && !normalized.endsWith(path.sep)) return realpathSync(normalized);
  }
  return null;
}
function withResponseUrl(response, url, type) {
  if (type) defineResponseFacts(response, { type });
  Object.defineProperty(response, 'url', { value: url, configurable: true, enumerable: true });
  const originalClone = response.clone.bind(response);
  Object.defineProperty(response, 'clone', {
    value: () => withResponseUrl(originalClone(), url, type),
    configurable: true,
    writable: true,
  });
  return response;
}
function responseFor(file) {
  const bytes = readArtifact(file);
  return withResponseUrl(
    new globalThis.Response(bytes, {
      status: 200,
      headers: servedContentType(file) ? { 'content-type': servedContentType(file) } : {},
    }),
    pathToFileURL(file).href,
  );
}
function resourceRequestMatches(entry, fact) {
  if (!entry || typeof entry !== 'object' || Array.isArray(entry)) return true;
  const request = entry.request;
  if (request === undefined || request === null) return true;
  if (!fact || typeof request !== 'object') return false;
  if (typeof request.method === 'string' && request.method.toUpperCase() !== String(fact.method ?? 'GET').toUpperCase()) {
    return false;
  }
  if (Object.prototype.hasOwnProperty.call(request, 'graphql')) {
    const expected = request.graphql;
    const actual = fact.graphql;
    if (!expected || typeof expected !== 'object' || typeof expected.query !== 'string') return false;
    if (!actual || actual.query !== expected.query) return false;
    if ((actual.operationName ?? null) !== (expected.operationName ?? null)) return false;
  }
  return true;
}
function selectResourceEntry(candidate, fact) {
  if (!Array.isArray(candidate)) return resourceRequestMatches(candidate, fact) ? candidate : undefined;
  const matches = candidate.filter((entry) => resourceRequestMatches(entry, fact));
  return matches.length === 1 ? matches[0] : undefined;
}
function resourceEntry(urlText, fact = null) {
  const resources = state.environment?.resources ?? state.resources ?? {};
  let absolute;
  let pathname = null;
  let pathWithQuery = null;
  let sameOrigin = false;
  try {
    absolute = new URL(urlText, baseUrl).href;
    const parsed = new URL(absolute);
    pathname = parsed.pathname;
    pathWithQuery = `${parsed.pathname}${parsed.search}`;
    sameOrigin = parsed.origin === executedOrigin();
  } catch {
    absolute = String(urlText);
  }
  const keys = [absolute];
  if (sameOrigin) keys.push(pathWithQuery, pathname);
  keys.push(String(urlText));
  for (const key of keys) {
    if (!key || !Object.prototype.hasOwnProperty.call(resources, key)) continue;
    const selected = selectResourceEntry(resources[key], fact);
    if (selected !== undefined) return selected;
  }
  return undefined;
}
function declaredResponse(exact, urlText) {
  const body = typeof exact.body === 'string' ? exact.body : JSON.stringify(exact.body);
  return withResponseUrl(
    new globalThis.Response(body, {
      status: 200,
      headers: { 'content-type': exact.contentType ?? 'application/json' },
    }),
    urlText,
  );
}
function answerDeclaredResource(urlText, fact = null) {
  const exact = resourceEntry(urlText, fact);
  if (exact === 'failed') return { failed: true };
  if (exact === 'unknown') return { unknown: true };
  if (exact && typeof exact === 'object' && 'body' in exact) {
    return {
      response: declaredResponse(exact, urlText),
      provenance: typeof exact.provenance === 'string' ? exact.provenance : 'mock',
    };
  }
  return {};
}
// These bytes travel in the request itself. Keep them inside the worker,
// including on failure, and never enqueue a payload as a remote candidate.
let inlineFetchBytes = 0;
function inlineFetch(absolute, input, init, facts) {
  const record = { url: 'data:', type: 'fetch', source: 'inline' };
  const fail = (reason) => {
    network.failed.push({ ...record, reason });
    throw new TypeError(reason);
  };
  const pending = (reason) => {
    network.pending.push({ ...record, reason });
    return new Promise(() => {});
  };
  const signal = init?.signal ?? input?.signal;
  if (signal?.aborted) {
    network.failed.push({ ...record, reason: 'aborted' });
    throw signal.reason;
  }
  if (facts.method !== 'GET' || facts.hasBody || (init?.integrity ?? input?.integrity)) {
    return pending('unsupported inline request');
  }
  const bytes = Buffer.byteLength(absolute);
  if (bytes > 1_048_576 || inlineFetchBytes + bytes > 8_388_608) {
    return pending('inline request byte limit');
  }
  inlineFetchBytes += bytes;
  const resources = state.environment?.resources ?? state.resources ?? {};
  const exact = Object.hasOwn(resources, absolute) ? resources[absolute] : undefined;
  if (exact === 'failed') return fail('declared inline resource failure');
  if (exact === 'unknown') return pending('declared inline resource unknown');
  if (exact && typeof exact === 'object' && 'body' in exact) {
    const response = declaredResponse(exact, absolute);
    network.answered.push({ ...record, source: 'declared', provenance: 'mock' });
    return response;
  }
  const data = parseDataUrl(absolute);
  if (!data) return fail('invalid data URL');
  const response = new globalThis.Response(data.body, {
    statusText: 'OK', headers: { 'content-type': data.mimeType.toString() },
  });
  network.answered.push({ ...record, bytes: data.body.byteLength });
  return withResponseUrl(response, absolute, 'basic');
}
async function controlledFetch(input, init = {}) {
  const urlText = typeof input === 'string' ? input : input?.url ?? String(input);
  const absolute = absoluteRequestUrl(urlText);
  if (!absolute) throw new TypeError('fetch URL cannot be parsed');
  if (credentialedRequest('fetch', absolute)) throw new TypeError('fetch URL contains credentials');
  const fact = await fetchRequestFacts(input, init, absolute);
  if (absolute.startsWith('data:')) return inlineFetch(absolute, input, init, fact);
  const declared = answerDeclaredResource(absolute, fact);
  if (declared.response) {
    network.answered.push({ url: absolute, type: 'fetch', source: 'declared', provenance: declared.provenance });
    return declared.response;
  }
  const local = localRequestFile(absolute, fact);
  if (local) {
    const response = responseFor(local);
    network.answered.push({ url: absolute, type: 'fetch', source: 'local-file', file: local });
    return response;
  }
  if (declared.failed) {
    network.failed.push({ url: absolute, type: 'fetch', source: 'declared' });
    throw new TypeError('fetch failed (declared resource failure)');
  }
  const ineligible = ineligibleRemoteRequestReason(fact, absolute);
  if (ineligible) {
    pendingRemoteRequest('fetch', absolute, fact, ineligible);
    return new Promise(() => {});
  }
  if (fact.mode === 'same-origin' && crossOriginUrl(absolute)) {
    const reason = `fetch ${absolute} is cross-origin while its request mode is same-origin; a browser rejects it with a network error`;
    network.failed.push({ url: absolute, type: 'fetch', source: 'remote-resource', reason });
    throw new TypeError(reason);
  }
  const remote = remoteResourceEntry(absolute);
  if (remote) {
    const decision = corsDecision(remote, absolute, {
      initiator: 'fetch',
      mode: fact.mode,
      credentialsMode: fact.credentials,
      origin: executedOrigin(),
    });
    if (decision.outcome === 'accepted') {
      network.answered.push({ url: absolute, type: 'fetch', source: 'remote-resource', sha256: remote.sha256, finalUrl: remote.finalUrl });
      return remoteScriptResponse(remote, absolute);
    }
    if (decision.outcome === 'opaque') {
      network.answered.push({ url: absolute, type: 'fetch', source: 'remote-resource', sha256: remote.sha256, opaque: true });
      return opaqueResponse();
    }
    if (decision.outcome === 'refused') {
      network.failed.push({ url: absolute, type: 'fetch', source: 'remote-resource', reason: decision.reason, sha256: remote.sha256, finalUrl: remote.finalUrl });
      throw new TypeError(decision.reason);
    }
    pendingRemoteRequest('fetch', absolute, fact, decision.reason);
    return new Promise(() => {});
  }
  pendingRemoteRequest('fetch', absolute, fact, 'no recorded remote response');
  return new Promise(() => {});
}
function installFetch() {
  define('fetch', controlledFetch);
}
installFetch();
function installXhr() {
  if (typeof window.EventTarget !== 'undefined') {
    const { Blob: XhrBlob, Uint8Array: XhrBytes, DOMException: XhrError } = window;
    const parseResponseJson = window.JSON.parse;
    class ControlledXHR extends window.EventTarget {
      #text = '';
      #hasAuthorHeaders = false;
      get responseText() {
        if (this.responseType !== '' && this.responseType !== 'text') {
          throw new XhrError('The response is not text.', 'InvalidStateError');
        }
        return this.#text;
      }
      constructor() {
        super();
        this.readyState = 0;
        this.status = 0;
        this.statusText = '';
        this.response = null;
        this.responseType = '';
        this.timeout = 0;
        this.withCredentials = false;
        this.onload = null;
        this.onerror = null;
        this.onreadystatechange = null;
        this.upload = new window.EventTarget();
      }
      open(method, url) {
        this.response = null;
        this.#text = '';
        this.#hasAuthorHeaders = false;
        this.__duiMethod = String(method ?? 'GET');
        this.__duiUrl = String(url);
        this.readyState = 1;
      }
      setRequestHeader(name, value) {
        String(name);
        String(value);
        this.#hasAuthorHeaders = true;
      }
      getAllResponseHeaders() { return this.__duiContentType ? `content-type: ${this.__duiContentType}\r\n` : ''; }
      getResponseHeader(name) { return String(name).toLowerCase() === 'content-type' ? (this.__duiContentType ?? null) : null; }
      __dispatch(type) {
        const event = new window.Event(type);
        this.dispatchEvent(event);
        const handler = this[`on${type}`];
        if (typeof handler === 'function') handler.call(this, event);
      }
      #complete(bytes, contentType) {
        this.readyState = 4;
        this.status = 200;
        // Copy only the visible bytes into the document realm. A file or
        // cached response can be a short view over a larger Node buffer.
        if (this.responseType === 'arraybuffer') {
          this.response = new XhrBytes(bytes).buffer;
        } else if (this.responseType === 'blob') {
          this.response = new XhrBlob([new XhrBytes(bytes)], { type: contentType ?? '' });
        } else {
          const text = new TextDecoder().decode(bytes);
          if (this.responseType === 'json') {
            try {
              this.response = parseResponseJson(text);
            } catch {
              this.response = null;
            }
          } else {
            this.#text = text;
            this.response = text;
          }
        }
        this.__duiContentType = contentType;
        this.__dispatch('readystatechange');
        this.__dispatch('load');
      }
      send(body = null) {
        const urlText = this.__duiUrl ?? '';
        const absolute = absoluteRequestUrl(urlText);
        if (!absolute || credentialedRequest('XMLHttpRequest', absolute)) {
          queueMicrotask(() => this.__dispatch('error'));
          return;
        }
        const fact = {
          method: String(this.__duiMethod ?? 'GET').toUpperCase(),
          mode: 'cors',
          credentials: this.withCredentials ? 'include' : 'same-origin',
          hasAuthorHeaders: this.#hasAuthorHeaders,
          hasBody: body !== null && body !== undefined,
          explicitCredentials: this.withCredentials === true,
          ...graphqlEvidenceFor(String(this.__duiMethod ?? 'GET').toUpperCase(), absolute, requestBodyText(body)),
        };
        const declared = answerDeclaredResource(absolute, fact);
        if (declared.response) {
          network.answered.push({ url: absolute, type: 'XMLHttpRequest', source: 'declared', provenance: declared.provenance });
          queueMicrotask(async () => this.#complete(new Uint8Array(await declared.response.arrayBuffer()), declared.response.headers.get('content-type')));
          return;
        }
        const local = localRequestFile(absolute, fact);
        if (local) {
          const bytes = readArtifact(local);
          network.answered.push({ url: absolute, type: 'XMLHttpRequest', source: 'local-file', file: local });
          queueMicrotask(() => this.#complete(bytes, servedContentType(local)));
          return;
        }
        if (declared.failed) {
          network.failed.push({ url: absolute, type: 'XMLHttpRequest', source: 'declared' });
          queueMicrotask(() => this.__dispatch('error'));
          return;
        }
        const ineligible = ineligibleRemoteRequestReason(fact, absolute);
        if (ineligible) {
          pendingRemoteRequest('XMLHttpRequest', absolute, fact, ineligible);
          return;
        }
        const remote = remoteResourceEntry(absolute);
        if (remote) {
          const decision = corsDecision(remote, absolute, {
            initiator: 'XMLHttpRequest',
            mode: 'cors',
            credentialsMode: fact.credentials,
            origin: executedOrigin(),
          });
          if (decision.outcome === 'accepted') {
            const bytes = remoteBodyBytes(remote) ?? Buffer.alloc(0);
            network.answered.push({ url: absolute, type: 'XMLHttpRequest', source: 'remote-resource', sha256: remote.sha256, finalUrl: remote.finalUrl });
            queueMicrotask(() => this.#complete(bytes, remote.contentType));
            return;
          }
          if (decision.outcome === 'refused') {
            network.failed.push({ url: absolute, type: 'XMLHttpRequest', source: 'remote-resource', reason: decision.reason, sha256: remote.sha256, finalUrl: remote.finalUrl });
            queueMicrotask(() => this.__dispatch('error'));
            return;
          }
          pendingRemoteRequest('XMLHttpRequest', absolute, fact, decision.reason);
          return;
        }
        pendingRemoteRequest('XMLHttpRequest', absolute, fact, 'no recorded remote response');
      }
      abort() {}
    }
    define('XMLHttpRequest', ControlledXHR);
  }
}
installXhr();

class PendingWebSocket extends window.EventTarget {
  constructor(url) {
    super();
    this.url = String(url);
    this.readyState = 0;
    network.pending.push({ url: this.url, type: 'WebSocket' });
  }
  send() {}
  close() { this.readyState = 3; }
}
class PendingEventSource extends window.EventTarget {
  constructor(url) {
    super();
    this.url = String(url);
    this.readyState = 0;
    network.pending.push({ url: this.url, type: 'EventSource' });
  }
  close() { this.readyState = 2; }
}
function installConnections() {
  PendingWebSocket.CONNECTING = 0;
  PendingWebSocket.OPEN = 1;
  PendingWebSocket.CLOSING = 2;
  PendingWebSocket.CLOSED = 3;
  define('WebSocket', PendingWebSocket);
  define('EventSource', PendingEventSource);
  if (!window.Worker) {
    define('Worker', class InertWorker {
      constructor(url) { network.pending.push({ url: String(url), type: 'Worker' }); }
      postMessage() {}
      terminate() {}
      addEventListener() {}
      removeEventListener() {}
    });
  }
  try {
    Object.defineProperty(window.navigator, 'sendBeacon', {
      configurable: true,
      value(url) {
        network.pending.push({ url: String(url), type: 'sendBeacon' });
        return false;
      },
    });
  } catch { /* navigator remains unknown rather than fabricated */ }
}
installConnections();
function isPotentiallyTrustworthyUrl(urlText) {
  let url;
  try {
    url = new URL(urlText);
  } catch {
    return false;
  }
  if (url.protocol === 'https:' || url.protocol === 'wss:' || url.protocol === 'file:') {
    return true;
  }
  if (url.protocol !== 'http:' && url.protocol !== 'ws:') {
    return false;
  }
  const host = url.hostname.toLowerCase();
  const bare = host.endsWith('.') ? host.slice(0, -1) : host;
  if (bare === 'localhost' || bare.endsWith('.localhost')) {
    return true;
  }
  if (host === '[::1]') {
    return true;
  }
  const ipv4 = /^127\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/.exec(host);
  if (ipv4) {
    return ipv4.slice(1).every((part) => Number(part) <= 255);
  }
  return false;
}
// Legacy editing commands and the asynchronous Clipboard API are distinct.
// This DOM has no editing backend. A capability check must not advertise a
// command that cannot run, or turn the query into a host clipboard operation.
function installEditingCommandProbe() {
  const documentPrototype = window.Document.prototype;
  if (!('queryCommandSupported' in documentPrototype) && !('execCommand' in documentPrototype)) {
    const documentElement = Object.getOwnPropertyDescriptor(documentPrototype, 'documentElement').get;
    Object.defineProperty(documentPrototype, 'queryCommandSupported', {
      configurable: true,
      enumerable: true,
      writable: true,
      value: function queryCommandSupported(command) {
        documentElement.call(this); // Use the DOM binding's receiver check.
        if (!arguments.length || typeof command === 'symbol') {
          throw new window.TypeError('queryCommandSupported requires a command string');
        }
        String(command); // DOMString conversion can have observable side effects.
        recordMissingBrowserApi('Document.execCommand');
        return false;
      },
    });
  }
}
installEditingCommandProbe();
const secureContext = isPotentiallyTrustworthyUrl(window.location?.href ?? baseUrl);
function installSecureContext() {
  try {
    Object.defineProperty(window, 'isSecureContext', {
      value: secureContext,
      enumerable: true,
      configurable: true,
    });
  } catch {
    define('isSecureContext', secureContext);
  }
}
installSecureContext();
function installClipboard() {
  if (secureContext) {
    const clipboardToken = Symbol('dui.clipboard');
    const ClipboardBase = window.EventTarget ?? class {};
    class Clipboard extends ClipboardBase {
      constructor(token) {
        if (token !== clipboardToken) {
          throw new window.TypeError('Illegal constructor');
        }
        super();
      }
      get [Symbol.toStringTag]() {
        return 'Clipboard';
      }
      writeText(data) {
        if (arguments.length < 1) {
          return window.Promise.reject(
            new window.TypeError("Failed to execute 'writeText' on 'Clipboard': 1 argument required, but only 0 present."),
          );
        }
        try {
          const text = String(data);
          clipboard.writes.push({ method: 'writeText', text });
          return window.Promise.resolve(undefined);
        } catch (error) {
          return window.Promise.reject(error);
        }
      }
      write(data) {
        if (arguments.length < 1) {
          return window.Promise.reject(
            new window.TypeError("Failed to execute 'write' on 'Clipboard': 1 argument required, but only 0 present."),
          );
        }
        if (data == null || typeof data[Symbol.iterator] !== 'function') {
          return window.Promise.reject(
            new window.TypeError("Failed to execute 'write' on 'Clipboard': The provided value cannot be converted to a sequence."),
          );
        }
        try {
          const items = [];
          for (const item of data) {
            const types = Array.isArray(item?.types) ? item.types.map(String) : [];
            items.push({ types });
          }
          clipboard.writes.push({ method: 'write', items });
          return window.Promise.resolve(undefined);
        } catch (error) {
          return window.Promise.reject(error);
        }
      }
      readText() {
        clipboard.reads.push({ method: 'readText', status: 'denied', error: 'NotAllowedError' });
        return window.Promise.reject(
          new window.DOMException('Read permission denied.', 'NotAllowedError'),
        );
      }
      read() {
        clipboard.reads.push({ method: 'read', status: 'denied', error: 'NotAllowedError' });
        return window.Promise.reject(
          new window.DOMException('Read permission denied.', 'NotAllowedError'),
        );
      }
    }
    class ClipboardItem {
      constructor(items, options = {}) {
        if (!items || typeof items !== 'object') {
          throw new window.TypeError('ClipboardItem requires an items record');
        }
        const entries = Object.entries(items);
        if (entries.length === 0) {
          throw new window.TypeError('ClipboardItem requires at least one entry');
        }
        this.__duiItems = new Map(entries);
        this.presentationStyle = options?.presentationStyle ?? 'unspecified';
      }
      get [Symbol.toStringTag]() {
        return 'ClipboardItem';
      }
      get types() {
        return Object.freeze([...this.__duiItems.keys()]);
      }
      getType(type) {
        if (!this.__duiItems.has(type)) {
          return window.Promise.reject(
            new window.DOMException(`The type '${type}' was not found`, 'NotFoundError'),
          );
        }
        return window.Promise.resolve(this.__duiItems.get(type));
      }
      static supports(type) {
        return ['text/plain', 'text/html', 'image/png'].includes(String(type));
      }
    }
    define('Clipboard', Clipboard);
    define('ClipboardItem', ClipboardItem);
    const clipboardInstance = new Clipboard(clipboardToken);
    try {
      const navigatorTarget = window.Navigator?.prototype ?? window.navigator;
      Object.defineProperty(navigatorTarget, 'clipboard', {
        configurable: true,
        enumerable: true,
        get() {
          return clipboardInstance;
        },
      });
    } catch { /* navigator remains unknown rather than fabricated */ }
  }
}
installClipboard();

// Standard CSS Font Loading API (FontFace / document.fonts FontFaceSet).
// The executor has no live network and no platform font catalog. URL-backed
// loads consume only the deterministic remote-resource input for this execution;
// buffer-backed loads parse the bytes the caller supplied. A face can therefore
// remain pending (input for a later execution round) or fail, but it never
// reports loaded before its bytes were actually read and structurally parsed.
const FONT_FACE_MAX_BYTES = 4 * 1024 * 1024;
const FONT_FACE_EVIDENCE_MAX_TOTAL_BYTES = 12 * 1024 * 1024;
const FONT_FACE_MAX_SOURCES = 16;
const fontFaceInternals = new WeakMap();
const fontFaceSetInternals = new WeakMap();
const runtimeFontFaces = [];
const allFontFaceSets = new Set();
const fontNetworkLedger = new Set();
let fontFaceSequence = 0;
let fontEnvironmentReady = window.document.readyState !== 'loading';
let fontParseContext = null;

function fontDomException(message, name) {
  return new window.DOMException(message, name);
}
function fontSyntaxError(message) {
  return fontDomException(message, 'SyntaxError');
}
function enqueueFontLoadingTask(callback) {
  enqueueVirtualTask(callback, { delay: 0, kind: 'font-loading' });
}
function fontHash(bytes) {
  return createHash('sha256').update(bytes).digest('hex');
}
function copyBufferSource(source) {
  if (ArrayBuffer.isView(source)) {
    return Buffer.from(new Uint8Array(source.buffer, source.byteOffset, source.byteLength));
  }
  if (source instanceof ArrayBuffer || Object.prototype.toString.call(source) === '[object ArrayBuffer]') {
    return Buffer.from(new Uint8Array(source));
  }
  return null;
}
function fontCssContext() {
  if (!fontParseContext) fontParseContext = cssParseContext.createVirtualContext(window, '@font-face');
  return fontParseContext;
}
function parseFontGrammar(input, grammar) {
  try {
    const parsed = cssParser.parseGrammar(String(input), grammar, fontCssContext());
    return parsed && !cssValues.isFailure(parsed) ? parsed : null;
  } catch {
    return null;
  }
}
function serializedCssValue(parsed, fallback) {
  try {
    const serialized = cssSerialize.serializeComponentValue(parsed);
    if (typeof serialized === 'string' && serialized.trim()) return serialized;
  } catch { /* jsdom's internal AST is heterogeneous; validation already succeeded */ }
  return String(fallback).trim().replace(/[\t\n\f\r ]+/g, ' ');
}
function cssAtomicText(node) {
  if (!node || typeof node !== 'object') return null;
  if (typeof node.value === 'string') return node.value;
  if (typeof node.value === 'number') return String(node.value);
  return null;
}
function cssFamilyName(node) {
  if (!node || typeof node !== 'object') return null;
  if (Array.isArray(node)) {
    const parts = node.map(cssFamilyName).filter((part) => part !== null && part !== '');
    if (!parts.length) return null;
    return parts.join(node.separator === ',' ? ', ' : ' ');
  }
  if (node.name === 'url') return null;
  return cssAtomicText(node);
}
function cssParseFamilyName(input) {
  const parsed = parseFontGrammar(input, '<font-family-name>');
  const family = parsed && cssFamilyName(parsed);
  if (!family) throw fontSyntaxError(`FontFace family ${String(input)} is not a valid <font-family-name>`);
  return family;
}
function cssParseUnicodeRanges(input) {
  const parsed = parseUrangeList(input);
  if (!parsed) throw fontSyntaxError(`unicodeRange ${String(input)} is not a valid <urange>#`);
  return parsed;
}
function parseFontDescriptorValue(name, input) {
  const grammars = {
    style: 'auto | normal | italic | left | right | oblique [ <angle [-90deg,90deg]>{1,2} ]?',
    weight: '<font-weight-absolute>{1,2} | auto',
    width: "auto | <'font-width'>{1,2}",
    variant: 'normal | small-caps',
    featureSettings: 'normal | <feature-tag-value>#',
    variationSettings: 'normal | [ <string> <number> ]#',
    display: 'auto | block | swap | fallback | optional',
    ascentOverride: '[ normal | <percentage [0,∞]> ]{1,2}',
    descentOverride: '[ normal | <percentage [0,∞]> ]{1,2}',
    lineGapOverride: '[ normal | <percentage [0,∞]> ]{1,2}',
    sizeAdjust: '<percentage [0,∞]>',
  };
  const grammar = grammars[name];
  if (!grammar) throw fontSyntaxError(`FontFace descriptor ${name} is unsupported`);
  const parsed = parseFontGrammar(input, grammar);
  if (!parsed) throw fontSyntaxError(`FontFace descriptor ${name} value ${String(input)} is invalid`);
  return serializedCssValue(parsed, input);
}
function numericPair(text, keywords) {
  const parts = String(text).trim().split(/\s+/).filter(Boolean);
  if (parts.length === 1 && Object.hasOwn(keywords, parts[0].toLowerCase())) {
    const value = keywords[parts[0].toLowerCase()];
    return [value, value];
  }
  const values = [];
  for (const part of parts.slice(0, 2)) {
    const match = /^(-?(?:\d+(?:\.\d+)?|\.\d+))%?$/.exec(part);
    if (!match) return null;
    values.push(Number(match[1]));
  }
  if (!values.length) return null;
  if (values.length === 1) values.push(values[0]);
  return [Math.min(values[0], values[1]), Math.max(values[0], values[1])];
}
function fontWeightRange(text) {
  return numericPair(text, { normal: 400, bold: 700, auto: 400 }) ?? [400, 400];
}
function fontWidthRange(text) {
  return numericPair(text, {
    normal: 100,
    auto: 100,
    'ultra-condensed': 50,
    'extra-condensed': 62.5,
    condensed: 75,
    'semi-condensed': 87.5,
    'semi-expanded': 112.5,
    expanded: 125,
    'extra-expanded': 150,
    'ultra-expanded': 200,
  }) ?? [100, 100];
}
function fontStyleCapabilities(text) {
  const normalized = String(text).trim().toLowerCase();
  if (normalized === 'italic') return { italic: [1, 1], oblique: null };
  if (normalized.startsWith('oblique')) {
    const angles = [...normalized.matchAll(/(-?(?:\d+(?:\.\d+)?|\.\d+))deg/g)].map((match) => Number(match[1]));
    if (!angles.length) angles.push(20);
    if (angles.length === 1) angles.push(angles[0]);
    return { italic: null, oblique: [Math.min(angles[0], angles[1]), Math.max(angles[0], angles[1])] };
  }
  return { italic: [0, 0], oblique: [0, 0] };
}
function recomputeFontFaceMatching(internal) {
  internal.matchWeight = fontWeightRange(internal.weight);
  internal.matchWidth = fontWidthRange(internal.width);
  internal.matchStyle = fontStyleCapabilities(internal.style);
  const unicode = cssParseUnicodeRanges(internal.unicodeRange);
  internal.unicodeRange = unicode.serialized;
  internal.matchUnicodeRanges = unicode.ranges;
}
function fontCaseless(family) {
  // CSS localized family matching is Unicode default caseless matching without
  // normalization or language tailoring. ECMAScript has no full casefold
  // operation; per-code-point lowercase is the closest deterministic primitive
  // and intentionally does not normalize compatibility sequences.
  return Array.from(family).map((character) => character.toLowerCase()).join('');
}
function parseFontSrcList(input) {
  const parsed = parseFontGrammar(input, '<font-src-list>');
  if (!parsed) throw fontSyntaxError('FontFace source is not a valid <font-src-list>');
  const entries = Array.isArray(parsed) ? parsed : [parsed];
  const meaningful = (node) => node && typeof node === 'object' &&
    (Array.isArray(node) || node.name !== undefined || node.value !== undefined);
  const functionValue = (node) => {
    if (!node || typeof node !== 'object') return null;
    if (typeof node.value?.value === 'string') return node.value.value;
    if (typeof node.value === 'string') return node.value;
    if (Array.isArray(node.value)) {
      const values = node.value.map((part) => cssAtomicText(part) ?? cssFamilyName(part)).filter(Boolean);
      return values.length ? values.join(' ') : null;
    }
    return cssAtomicText(node.value) ?? cssFamilyName(node.value);
  };
  const out = [];
  for (const entry of entries) {
    if (!meaningful(entry) || out.length >= FONT_FACE_MAX_SOURCES) continue;
    if (!Array.isArray(entry) && entry.name === 'local') {
      const family = cssFamilyName(entry.value) ?? functionValue(entry);
      if (family) out.push({ kind: 'local', family });
      continue;
    }
    const parts = (Array.isArray(entry) ? entry : [entry]).filter(meaningful);
    const urlNode = parts.find((part) => part?.types?.includes('<url>') || part?.name === 'url');
    if (!urlNode) continue;
    const raw = typeof urlNode.value === 'string'
      ? urlNode.value
      : Array.isArray(urlNode.value) && typeof urlNode.value[0]?.value === 'string'
        ? urlNode.value[0].value
        : null;
    if (raw === null) continue;
    let format = null;
    const tech = [];
    for (const part of parts) {
      if (part === urlNode) continue;
      if (part?.name === 'format') {
        const value = functionValue(part);
        if (value) format = value;
      } else if (part?.name === 'tech') {
        const values = Array.isArray(part.value) ? part.value : [part.value];
        for (const item of values) {
          const value = cssAtomicText(item) ?? cssFamilyName(item);
          if (value) tech.push(value);
        }
      }
    }
    out.push({ kind: 'url', url: raw, ...(format ? { format } : {}), ...(tech.length ? { tech } : {}) });
  }
  if (!out.length) throw fontSyntaxError('FontFace source contains no usable local() or url() source');
  return out;
}
function u16be(bytes, offset) {
  return offset + 2 <= bytes.length ? bytes.readUInt16BE(offset) : null;
}
function u32be(bytes, offset) {
  return offset + 4 <= bytes.length ? bytes.readUInt32BE(offset) : null;
}
function validateFontTables(tags, table) {
  for (const tag of ['cmap', 'head', 'hhea', 'hmtx', 'maxp']) {
    if (!tags.has(tag)) return `required font table ${tag} is missing`;
  }
  const head = table('head');
  const hhea = table('hhea');
  const hmtx = table('hmtx');
  const maxp = table('maxp');
  const cmap = table('cmap');
  if (!head || head.length < 54 || !u16be(head, 18)) return 'the font head table is missing, truncated, or has a zero unitsPerEm';
  if (!hhea || hhea.length < 36) return 'the font hhea table is missing or truncated';
  if (!maxp || maxp.length < 6) return 'the font maxp table is missing or truncated';
  if (!hmtx) return 'the font hmtx table is missing';
  const glyphCount = u16be(maxp, 4) ?? 0;
  const metricCount = u16be(hhea, 34) ?? 0;
  if (!metricCount || metricCount > glyphCount) return 'the font horizontal metric count is inconsistent with its glyph count';
  if (hmtx.length < metricCount * 4 + Math.max(0, glyphCount - metricCount) * 2) {
    return 'the font hmtx table is truncated for its glyph metrics';
  }
  if (!cmap || cmap.length < 4) return 'the font cmap table is missing or truncated';
  const cmapCount = u16be(cmap, 2) ?? 0;
  if (!cmapCount || 4 + cmapCount * 8 > cmap.length) return 'the font cmap encoding directory is truncated';
  for (let index = 0; index < cmapCount; index += 1) {
    const offset = u32be(cmap, 4 + index * 8 + 4);
    if (!Number.isInteger(offset) || offset + 2 > cmap.length) return 'a font cmap subtable is outside the cmap table';
  }
  return null;
}
function parseSfntFont(bytes) {
  if (bytes.length < 12) return { ok: false, reason: 'font data is shorter than an sfnt offset table' };
  const flavor = bytes.subarray(0, 4).toString('latin1');
  if (flavor === 'ttcf') return { ok: false, reason: 'font collections are unsupported by the bounded executor' };
  const flavorNumber = u32be(bytes, 0);
  const kind = flavorNumber === 0x00010000 || flavor === 'true' || flavor === 'typ1'
    ? 'truetype'
    : flavor === 'OTTO' ? 'opentype' : null;
  if (!kind) return { ok: false, reason: 'font data has no supported sfnt, WOFF, or WOFF2 signature' };
  const count = u16be(bytes, 4) ?? 0;
  if (!count || 12 + count * 16 > bytes.length) return { ok: false, reason: 'the sfnt table directory is truncated' };
  const tags = new Set();
  const ranges = new Map();
  for (let index = 0; index < count; index += 1) {
    const at = 12 + index * 16;
    const tag = bytes.subarray(at, at + 4).toString('latin1');
    const offset = u32be(bytes, at + 8);
    const length = u32be(bytes, at + 12);
    if (!Number.isInteger(offset) || !Number.isInteger(length) || offset > bytes.length || length > bytes.length - offset) {
      return { ok: false, reason: `font table ${tag} lies outside the file` };
    }
    if (tags.has(tag)) return { ok: false, reason: `font table ${tag} is duplicated` };
    tags.add(tag);
    ranges.set(tag, [offset, length]);
  }
  const reason = validateFontTables(tags, (tag) => {
    const range = ranges.get(tag);
    return range ? bytes.subarray(range[0], range[0] + range[1]) : null;
  });
  return reason ? { ok: false, reason } : { ok: true, format: kind };
}
function parseWoffFont(bytes) {
  if (bytes.length < 44 || bytes.subarray(0, 4).toString('latin1') !== 'wOFF') return null;
  if (u32be(bytes, 8) !== bytes.length) return { ok: false, reason: 'the WOFF length field does not match the byte length' };
  const flavorNumber = u32be(bytes, 4);
  const flavor = bytes.subarray(4, 8).toString('latin1');
  const format = flavorNumber === 0x00010000 || flavor === 'true' || flavor === 'typ1'
    ? 'truetype'
    : flavor === 'OTTO' ? 'opentype' : null;
  if (!format) return { ok: false, reason: 'the WOFF sfnt flavor is unsupported' };
  const count = u16be(bytes, 12) ?? 0;
  if (!count || 44 + count * 20 > bytes.length) return { ok: false, reason: 'the WOFF table directory is truncated' };
  const tags = new Set();
  const tables = new Map();
  let decodedTotal = 0;
  for (let index = 0; index < count; index += 1) {
    const at = 44 + index * 20;
    const tag = bytes.subarray(at, at + 4).toString('latin1');
    const offset = u32be(bytes, at + 4);
    const compressedLength = u32be(bytes, at + 8);
    const originalLength = u32be(bytes, at + 12);
    if (!Number.isInteger(offset) || !Number.isInteger(compressedLength) || !Number.isInteger(originalLength)
      || compressedLength > originalLength || originalLength > 8 * 1024 * 1024
      || offset > bytes.length || compressedLength > bytes.length - offset) {
      return { ok: false, reason: `WOFF table ${tag} has inconsistent bounds` };
    }
    if (tags.has(tag)) return { ok: false, reason: `WOFF table ${tag} is duplicated` };
    decodedTotal += originalLength;
    if (decodedTotal > 16 * 1024 * 1024) return { ok: false, reason: 'the decoded WOFF table data exceeds the executor bound' };
    let table = bytes.subarray(offset, offset + compressedLength);
    if (compressedLength < originalLength) {
      try {
        table = inflateSync(table);
      } catch {
        return { ok: false, reason: `WOFF table ${tag} does not decompress` };
      }
    }
    if (table.length !== originalLength) return { ok: false, reason: `WOFF table ${tag} decoded to the wrong length` };
    tags.add(tag);
    tables.set(tag, table);
  }
  const reason = validateFontTables(tags, (tag) => tables.get(tag) ?? null);
  return reason ? { ok: false, reason } : { ok: true, format: 'woff' };
}
function readWoff2Base128(bytes, position) {
  let value = 0;
  for (let index = 0; index < 5; index += 1) {
    if (position.index >= bytes.length) return null;
    const byte = bytes[position.index++];
    if ((index === 0 && byte === 0x80) || (value & 0xfe000000) !== 0) return null;
    value = (value << 7) | (byte & 0x7f);
    if ((byte & 0x80) === 0) return value;
  }
  return null;
}
const WOFF2_TAGS = [
  'cmap', 'head', 'hhea', 'hmtx', 'maxp', 'name', 'OS/2', 'post', 'cvt ', 'fpgm',
  'glyf', 'loca', 'prep', 'CFF ', 'VORG', 'EBDT', 'EBLC', 'gasp', 'hdmx', 'kern',
  'LTSH', 'PCLT', 'VDMX', 'vhea', 'vmtx', 'BASE', 'GDEF', 'GPOS', 'GSUB', 'EBSC',
  'JSTF', 'MATH', 'CBDT', 'CBLC', 'COLR', 'CPAL', 'SVG ', 'sbix', 'acnt', 'avar',
  'bdat', 'bloc', 'bsln', 'cvar', 'fdsc', 'feat', 'fmtx', 'fvar', 'gvar', 'hsty',
  'just', 'lcar', 'mort', 'morx', 'opbd', 'prop', 'trak', 'Zapf', 'Silf', 'Glat',
  'Gloc', 'Feat', 'Sill',
];
function parseWoff2Font(bytes) {
  if (bytes.length < 48 || bytes.subarray(0, 4).toString('latin1') !== 'wOF2') return null;
  if (bytes.subarray(4, 8).toString('latin1') === 'ttcf' || u32be(bytes, 8) !== bytes.length) {
    return { ok: false, reason: 'the WOFF2 header is a collection or has the wrong length' };
  }
  const count = u16be(bytes, 12) ?? 0;
  const compressedLength = u32be(bytes, 20) ?? 0;
  if (!count || count > 256) return { ok: false, reason: 'the WOFF2 table count is invalid' };
  const position = { index: 48 };
  const presence = new Set();
  const ranges = new Map();
  let outputLength = 0;
  for (let index = 0; index < count; index += 1) {
    if (position.index >= bytes.length) return { ok: false, reason: 'the WOFF2 table directory is truncated' };
    const flag = bytes[position.index++];
    const tagIndex = flag & 0x3f;
    const transform = flag >> 6;
    let tag = WOFF2_TAGS[tagIndex];
    if (tagIndex === 0x3f) {
      if (position.index + 4 > bytes.length) return { ok: false, reason: 'a custom WOFF2 table tag is truncated' };
      tag = bytes.subarray(position.index, position.index + 4).toString('latin1');
      position.index += 4;
    }
    if (!tag) return { ok: false, reason: 'the WOFF2 table directory uses an unknown tag index' };
    const original = readWoff2Base128(bytes, position);
    if (original === null) return { ok: false, reason: 'a WOFF2 table length is invalid' };
    const transformed = (tag === 'glyf' || tag === 'loca') ? transform === 0 : tag === 'hmtx' ? transform === 1 : transform !== 0;
    const stored = transformed ? readWoff2Base128(bytes, position) : original;
    if (stored === null) return { ok: false, reason: 'a transformed WOFF2 table length is invalid' };
    const end = outputLength + stored;
    if (end > 8 * 1024 * 1024 || presence.has(tag)) return { ok: false, reason: 'the WOFF2 table data exceeds bounds or is duplicated' };
    presence.add(tag);
    if (!transformed) ranges.set(tag, [outputLength, end]);
    outputLength = end;
  }
  if (position.index + compressedLength > bytes.length) return { ok: false, reason: 'the WOFF2 compressed data is truncated' };
  let block;
  try {
    block = brotliDecompressSync(bytes.subarray(position.index, position.index + compressedLength));
  } catch {
    return { ok: false, reason: 'the WOFF2 compressed data does not decompress' };
  }
  if (block.length !== outputLength) return { ok: false, reason: 'the WOFF2 decoded table data has the wrong length' };
  const raw = (tag) => {
    const range = ranges.get(tag);
    return range ? block.subarray(range[0], range[1]) : null;
  };
  for (const tag of ['cmap', 'head', 'hhea', 'hmtx', 'maxp']) {
    if (!presence.has(tag)) return { ok: false, reason: `required font table ${tag} is missing` };
  }
  const transformedHmtx = presence.has('hmtx') && !ranges.has('hmtx');
  if (!transformedHmtx) {
    const reason = validateFontTables(presence, raw);
    if (reason) return { ok: false, reason };
  } else {
    const partial = new Set([...presence].filter((tag) => tag !== 'hmtx'));
    const head = raw('head');
    const hhea = raw('hhea');
    const maxp = raw('maxp');
    const cmap = raw('cmap');
    if (!head || head.length < 54 || !u16be(head, 18) || !hhea || hhea.length < 36 || !maxp || maxp.length < 6 || !cmap || cmap.length < 4 || !partial.has('cmap')) {
      return { ok: false, reason: 'a required untransformed WOFF2 table is truncated' };
    }
  }
  return { ok: true, format: 'woff2' };
}
function parseFontData(bytes) {
  if (!bytes?.length) return { ok: false, reason: 'font data is empty' };
  if (bytes.length > FONT_FACE_MAX_BYTES) return { ok: false, reason: `font data exceeds the ${FONT_FACE_MAX_BYTES}-byte executor bound` };
  const signature = bytes.subarray(0, 4).toString('latin1');
  if (signature === 'wOFF') return parseWoffFont(bytes);
  if (signature === 'wOF2') return parseWoff2Font(bytes);
  return parseSfntFont(bytes);
}
function fontFormatHintAccepted(parsed, hint) {
  if (!hint) return true;
  const normalized = hint.toLowerCase();
  if (normalized === 'truetype' || normalized === 'opentype') return parsed.format === normalized;
  if (normalized === 'woff' || normalized === 'woff2') return parsed.format === normalized;
  return false;
}
function fontTechSupported(values) {
  if (!values?.length) return true;
  const unsupported = new Set(['incremental', 'features-graphite']);
  return values.every((value) => !unsupported.has(value.toLowerCase()));
}
function noteFontNetwork(status, url, extra = {}) {
  const key = `${status}\0${url}\0${extra.source ?? ''}\0${extra.sha256 ?? ''}`;
  if (fontNetworkLedger.has(key)) return;
  fontNetworkLedger.add(key);
  network[status].push({ url, type: 'font', ...extra });
}
function fontRequestFact() {
  return {
    method: 'GET',
    mode: 'cors',
    credentials: 'same-origin',
    hasAuthorHeaders: false,
    hasBody: false,
    explicitCredentials: false,
  };
}
function fontRemoteResourceEntry(urlText) {
  const resources = state.environment?.remoteFontResources ?? {};
  let href;
  try {
    const url = new URL(urlText, documentBaseUrl());
    url.hash = '';
    href = url.href;
  } catch {
    return undefined;
  }
  return Object.hasOwn(resources, href) ? resources[href] : undefined;
}
function fontSourceResolution(resolution, internal) {
  internal.loadEvidence.attempts.push(resolution);
  return resolution;
}
function attemptFontSource(internal, source) {
  if (source.kind === 'local') {
    return fontSourceResolution({
      kind: 'local', family: source.family, outcome: 'unavailable',
      reason: 'the deterministic executor has no installed local font catalog',
    }, internal);
  }
  if (!fontTechSupported(source.tech)) {
    return fontSourceResolution({
      kind: 'url', url: source.url, outcome: 'unsupported',
      reason: 'the font source requires unsupported font technology',
    }, internal);
  }
  let absolute;
  try {
    const parsed = new URL(source.url, documentBaseUrl());
    parsed.hash = '';
    absolute = parsed.href;
  } catch {
    return fontSourceResolution({ kind: 'url', url: source.url, outcome: 'failure', reason: 'the font source URL is invalid' }, internal);
  }
  const common = {
    kind: 'url', url: source.url, resolvedUrl: absolute,
    ...(source.format ? { formatHint: source.format } : {}),
  };
  if (absolute.startsWith('data:')) {
    const data = parseDataUrl(absolute);
    if (!data) return fontSourceResolution({ ...common, outcome: 'failure', reason: 'the font data URL is invalid' }, internal);
    const bytes = Buffer.from(data.body);
    const parsed = parseFontData(bytes);
    if (!parsed.ok || !fontFormatHintAccepted(parsed, source.format)) {
      return fontSourceResolution({
        ...common, outcome: 'failure', bytes: bytes.length, sha256: fontHash(bytes),
        reason: parsed.ok ? 'the font data does not match its format hint' : parsed.reason,
      }, internal);
    }
    noteFontNetwork('answered', absolute, { source: 'data-url', sha256: fontHash(bytes), bytes: bytes.length });
    return {
      ...common, outcome: 'loaded', sourceKind: 'data-url', bytes,
      contentType: data.mimeType.toString(), format: parsed.format,
    };
  }
  if (new URL(absolute).origin === executedOrigin() || absolute.startsWith('file:')) {
    const file = resolveLocal(absolute);
    if (!file) {
      return fontSourceResolution({ ...common, outcome: 'failure', reason: 'the same-origin font file is unavailable in the confined artifact' }, internal);
    }
    let bytes;
    try {
      bytes = readArtifact(file);
    } catch (error) {
      return fontSourceResolution({
        ...common, outcome: 'failure', file,
        reason: `the same-origin font file could not be read: ${error instanceof Error ? error.message : String(error)}`,
      }, internal);
    }
    const parsed = parseFontData(bytes);
    const sha256 = fontHash(bytes);
    if (!parsed.ok || !fontFormatHintAccepted(parsed, source.format)) {
      noteFontNetwork('answered', absolute, { source: 'local-file', file, sha256, bytes: bytes.length });
      return fontSourceResolution({
        ...common, outcome: 'failure', file, bytes: bytes.length, sha256,
        reason: parsed.ok ? 'the font data does not match its format hint' : parsed.reason,
      }, internal);
    }
    noteFontNetwork('answered', absolute, { source: 'local-file', file, sha256, bytes: bytes.length });
    return { ...common, outcome: 'loaded', sourceKind: 'local-file', file, bytes, format: parsed.format };
  }
  const entry = fontRemoteResourceEntry(absolute);
  if (!entry) {
    pendingRemoteRequest('font', absolute, fontRequestFact(), 'no recorded remote response');
    return fontSourceResolution({ ...common, outcome: 'pending', reason: 'no recorded remote response' }, internal);
  }
  if (entry.status !== 'fetched') {
    noteFontNetwork('failed', absolute, { source: 'remote-resource', reason: entry.reason ?? 'remote font is unavailable' });
    return fontSourceResolution({ ...common, outcome: 'failure', reason: `remote font is unavailable: ${entry.reason ?? 'no reason recorded'}` }, internal);
  }
  if (entry.requestOrigin !== 'https://dui.local') {
    const reason = 'the recorded response was not fetched in CORS font mode';
    noteFontNetwork('failed', absolute, { source: 'remote-resource', reason });
    return fontSourceResolution({ ...common, outcome: 'failure', reason }, internal);
  }
  if (entry.accessControlAllowOrigin !== '*') {
    const reason = 'the remote font response lacks origin-independent Access-Control-Allow-Origin: *';
    noteFontNetwork('failed', absolute, { source: 'remote-resource', reason });
    return fontSourceResolution({ ...common, outcome: 'failure', reason }, internal);
  }
  const bytes = remoteBodyBytes(entry) ? Buffer.from(remoteBodyBytes(entry)) : null;
  const sha256 = bytes ? fontHash(bytes) : null;
  if (!bytes || sha256 !== entry.sha256) {
    const reason = 'the recorded remote font bytes are missing or contradict their content hash';
    noteFontNetwork('failed', absolute, { source: 'remote-resource', reason });
    return fontSourceResolution({ ...common, outcome: 'failure', reason }, internal);
  }
  noteFontNetwork('answered', absolute, {
    source: 'remote-resource', sha256, bytes: bytes.length,
    ...(typeof entry.finalUrl === 'string' ? { finalUrl: entry.finalUrl } : {}),
  });
  const parsed = parseFontData(bytes);
  if (!parsed.ok || !fontFormatHintAccepted(parsed, source.format)) {
    return fontSourceResolution({
      ...common, outcome: 'failure', bytes: bytes.length, sha256,
      ...(typeof entry.finalUrl === 'string' ? { finalUrl: entry.finalUrl } : {}),
      reason: parsed.ok ? 'the font data does not match its format hint' : parsed.reason,
    }, internal);
  }
  return {
    ...common, outcome: 'loaded', sourceKind: 'remote-resource', bytes, sha256,
    contentType: typeof entry.contentType === 'string' ? entry.contentType : undefined,
    finalUrl: typeof entry.finalUrl === 'string' ? entry.finalUrl : absolute,
    format: parsed.format,
  };
}
function chooseFontSource(internal) {
  internal.loadEvidence.attempts = [];
  for (const source of internal.sources) {
    const outcome = attemptFontSource(internal, source);
    if (outcome.outcome === 'loaded' || outcome.outcome === 'pending') return outcome;
  }
  const last = internal.loadEvidence.attempts.at(-1);
  return {
    outcome: 'failure',
    reason: last?.reason ?? 'the font source list contains no usable source',
  };
}
function updateFontSetAfterFace(setInternal, faceInternal, loaded) {
  const loading = setInternal.loadingFonts;
  const index = loading.indexOf(faceInternal.object);
  if (index < 0) return;
  loading.splice(index, 1);
  if (loaded) setInternal.loadedFonts.push(faceInternal.object);
  else setInternal.failedFonts.push(faceInternal.object);
  if (!loading.length) switchFontSetLoaded(setInternal);
}
function completeFontFace(faceInternal, outcome) {
  if (faceInternal.status !== 'loading') return;
  faceInternal.status = outcome.ok ? 'loaded' : 'error';
  faceInternal.loadEvidence.state = faceInternal.status;
  faceInternal.loadEvidence.reason = outcome.ok ? undefined : outcome.reason;
  faceInternal.loadEvidence.errorName = outcome.ok ? undefined : outcome.errorName;
  if (outcome.ok && outcome.source) faceInternal.loadEvidence.source = outcome.source;
  if (outcome.ok) faceInternal.resolve(faceInternal.object);
  else faceInternal.reject(fontDomException(outcome.reason, outcome.errorName));
  for (const setInternal of faceInternal.sets) updateFontSetAfterFace(setInternal, faceInternal, outcome.ok);
}
function markFontFaceLoading(faceInternal) {
  if (faceInternal.status === 'unloaded') faceInternal.status = 'loading';
  faceInternal.loadEvidence.state = 'loading';
  for (const setInternal of faceInternal.sets) {
    if (!setInternal.loadingFonts.includes(faceInternal.object)) {
      if (!setInternal.loadingFonts.length) switchFontSetLoading(setInternal);
      setInternal.loadingFonts.push(faceInternal.object);
    }
  }
}
function fontFaceEvent(type, set, faces = []) {
  let event;
  try {
    event = new window.Event(type);
  } catch {
    event = { type, target: set, currentTarget: set };
  }
  try {
    Object.defineProperty(event, 'fontfaces', {
      value: Object.freeze(faces.slice()),
      configurable: true,
    });
  } catch { /* event construction evidence is best-effort in jsdom */ }
  try {
    set.dispatchEvent(event);
  } catch { /* listener exceptions are reported through jsdom error handling */ }
  const handler = set[`on${type}`];
  if (typeof handler === 'function') handler.call(set, event);
}
function replaceFontSetReadyPromise(setInternal) {
  const parts = makeFontFacePromiseParts();
  setInternal.readyPromise = parts.promise;
  setInternal.readyResolve = parts.resolve;
  setInternal.readyFulfilled = false;
}
function switchFontSetLoading(setInternal) {
  if (setInternal.status === 'loading') return;
  setInternal.status = 'loading';
  if (setInternal.readyFulfilled) replaceFontSetReadyPromise(setInternal);
  enqueueFontLoadingTask(() => fontFaceEvent('loading', setInternal.object));
}
function switchFontSetLoaded(setInternal) {
  if (setInternal.status === 'loaded' && !setInternal.stuck) return;
  if (!fontEnvironmentReady) {
    setInternal.stuck = true;
    return;
  }
  setInternal.stuck = false;
  setInternal.status = 'loaded';
  setInternal.readyFulfilled = true;
  setInternal.readyResolve(setInternal.object);
  enqueueFontLoadingTask(() => {
    const loaded = setInternal.loadedFonts.splice(0);
    const failed = setInternal.failedFonts.splice(0);
    fontFaceEvent('loadingdone', setInternal.object, loaded);
    if (failed.length) fontFaceEvent('loadingerror', setInternal.object, failed);
  });
}
function completeFontEnvironment() {
  fontEnvironmentReady = true;
  for (const set of allFontFaceSets) {
    const internal = fontFaceSetInternals.get(set);
    if (internal?.stuck || (internal && internal.status === 'loading' && !internal.loadingFonts.length)) {
      switchFontSetLoaded(internal);
    }
  }
}
function parseFontWeightRequest(value) {
  const numeric = Number(value);
  if (Number.isFinite(numeric)) return Math.min(1000, Math.max(1, numeric));
  return String(value).toLowerCase() === 'bold' ? 700 : 400;
}
function fontWidthKeywordValue(value) {
  return fontWidthRange(String(value))[0];
}
function parseFontShorthand(input) {
  const text = String(input);
  if (/^(?:inherit|initial|revert(?:-layer)?|unset)$/i.test(text.trim())) {
    throw fontSyntaxError('CSS-wide keywords are not valid in FontFaceSet font matching input');
  }
  let parsed;
  try {
    parsed = cssParser.parseDestructuredDeclaration('font', text, false, window.document.body ?? window.document.documentElement ?? window);
  } catch {
    parsed = null;
  }
  if (!parsed || cssValues.isFailure(parsed) || !Array.isArray(parsed.value)) {
    throw fontSyntaxError(`${text} is not a valid CSS font shorthand`);
  }
  const [settings, , , families] = parsed.value;
  if (!Array.isArray(families)) return { system: true, families: [], style: 'normal', weight: 400, width: 100 };
  const familyList = [];
  for (const familyNode of Array.isArray(families) ? families : [families]) {
    if (!familyNode || (typeof familyNode === 'object' && !Array.isArray(familyNode) && familyNode.value === undefined && !familyNode.types?.length)) continue;
    const family = cssFamilyName(familyNode);
    if (family) familyList.push(family);
  }
  if (!familyList.length) throw fontSyntaxError(`${text} does not contain a font family`);
  const values = { style: 'normal', variant: 'normal', weight: 'normal', width: 'normal' };
  if (Array.isArray(settings)) {
    for (const part of settings.slice(0, 4)) {
      const types = part?.types ?? [];
      const value = cssAtomicText(part) ?? cssFamilyName(part);
      if (!value) continue;
      if (types.includes("<'font-style'>")) values.style = value;
      else if (types.includes('<font-variant-css2>')) values.variant = value;
      else if (types.includes("<'font-weight'>") || types.includes('<font-weight-absolute>')) values.weight = value;
      else if (types.includes('<font-width-css3>') || types.includes("<'font-width'>")) values.width = value;
    }
  }
  return {
    system: false,
    families: familyList,
    style: values.style,
    weight: parseFontWeightRequest(values.weight),
    width: fontWidthKeywordValue(values.width),
  };
}
function directionalRangeRank(range, desired, belowFirst) {
  if (desired >= range[0] && desired <= range[1]) return [0, 0];
  const below = range[1] < desired ? desired - range[1] : null;
  const above = range[0] > desired ? range[0] - desired : null;
  if (below !== null) return belowFirst ? [1, below] : [2, below];
  return belowFirst ? [2, above ?? 0] : [1, above ?? 0];
}
function fontWeightRank(range, desired) {
  if (desired >= range[0] && desired <= range[1]) return [0, 0];
  if (desired >= 400 && desired <= 500) {
    if (range[0] > desired && range[0] <= 500) return [1, range[0] - desired];
    if (range[1] < desired) return [2, desired - range[1]];
    return [3, Math.max(0, range[0] - desired)];
  }
  return directionalRangeRank(range, desired, desired < 400 ? true : false);
}
function positiveRangeDistance(range, threshold = 0) {
  if (!range || range[1] <= threshold) return Infinity;
  return Math.max(range[0] - threshold, 0);
}
function negativeRangeDistance(range, threshold = 0) {
  if (!range || range[0] >= threshold) return Infinity;
  return Math.abs(Math.min(range[1], threshold) - threshold);
}
function fontStyleRank(capabilities, request) {
  const styleText = String(request.style ?? 'normal').toLowerCase();
  if (styleText === 'italic') {
    if (capabilities.italic && capabilities.italic[0] <= 1 && capabilities.italic[1] >= 1) return [0, 0];
    const positiveItalic = positiveRangeDistance(capabilities.italic, 0);
    if (Number.isFinite(positiveItalic)) return [1, positiveItalic];
    const highOblique = capabilities.oblique && capabilities.oblique[1] >= 11
      ? Math.max(0, capabilities.oblique[0] - 11) : Infinity;
    if (Number.isFinite(highOblique)) return [2, highOblique];
    const positiveOblique = positiveRangeDistance(capabilities.oblique, 0);
    if (Number.isFinite(positiveOblique)) return [3, positiveOblique];
    const negativeItalic = negativeRangeDistance(capabilities.italic, 0) || (capabilities.italic?.[1] === 0 ? 0 : Infinity);
    if (Number.isFinite(negativeItalic)) return [4, negativeItalic];
    const negativeOblique = negativeRangeDistance(capabilities.oblique, 0) || (capabilities.oblique?.[1] === 0 ? 0 : Infinity);
    return [5, Number.isFinite(negativeOblique) ? negativeOblique : 0];
  }
  if (styleText.startsWith('oblique')) {
    const angleMatch = /(-?(?:\d+(?:\.\d+)?|\.\d+))deg/.exec(styleText);
    const sign = angleMatch && Number(angleMatch[1]) < 0 ? -1 : 1;
    const angle = Math.abs(angleMatch ? Number(angleMatch[1]) : 20);
    const range = sign > 0 ? capabilities.oblique : capabilities.oblique && [-capabilities.oblique[1], -capabilities.oblique[0]];
    if (range && range[0] <= angle && range[1] >= angle) return [0, 0];
    const positiveOblique = positiveRangeDistance(range, 0);
    if (Number.isFinite(positiveOblique)) return [1, positiveOblique];
    const positiveItalic = positiveRangeDistance(capabilities.italic, 0);
    if (Number.isFinite(positiveItalic)) return [2, positiveItalic];
    return [3, 0];
  }
  if (capabilities.oblique && capabilities.oblique[0] <= 0 && capabilities.oblique[1] >= 0) return [0, 0];
  if (capabilities.italic && capabilities.italic[0] <= 0 && capabilities.italic[1] >= 0) return [0, 0];
  const positiveOblique = positiveRangeDistance(capabilities.oblique, 0);
  if (Number.isFinite(positiveOblique)) return [1, positiveOblique];
  const positiveItalic = positiveRangeDistance(capabilities.italic, 0);
  if (Number.isFinite(positiveItalic)) return [2, positiveItalic];
  const negativeOblique = negativeRangeDistance(capabilities.oblique, 0);
  if (Number.isFinite(negativeOblique)) return [3, negativeOblique];
  return [4, negativeRangeDistance(capabilities.italic, 0)];
}
function compareRank(left, right) {
  const length = Math.max(left.length, right.length);
  for (let index = 0; index < length; index += 1) {
    const a = left[index] ?? 0;
    const b = right[index] ?? 0;
    if (a !== b) return a < b ? -1 : 1;
  }
  return 0;
}
function faceCoversText(faceInternal, text) {
  if (!text.length) return false;
  for (const character of text) {
    const codepoint = character.codePointAt(0);
    if (faceInternal.matchUnicodeRanges.some(([from, to]) => codepoint >= from && codepoint <= to)) return true;
  }
  return false;
}
function selectFontFacesForFamily(faces, request) {
  let best = null;
  for (const face of faces) {
    const internal = fontFaceInternals.get(face);
    if (!internal) continue;
    const rank = [
      ...directionalRangeRank(internal.matchWidth, request.width, request.width <= 100),
      ...fontStyleRank(internal.matchStyle, request),
      ...fontWeightRank(internal.matchWeight, request.weight),
      internal.sequence,
    ];
    if (!best || compareRank(rank, best.rank) < 0) best = { face, internal, rank };
  }
  if (!best) return [];
  const keyOf = (internal) => `${internal.width}\0${internal.style}\0${internal.weight}`;
  const key = keyOf(best.internal);
  return faces.filter((face) => {
    const internal = fontFaceInternals.get(face);
    return internal && keyOf(internal) === key;
  });
}
function findMatchingFontFaces(setInternal, font, text) {
  const request = parseFontShorthand(font);
  if (request.system) return null;
  let faces = [];
  for (const family of request.families) {
    const key = fontCaseless(family);
    const familyFaces = [...setInternal.faces].filter((face) => {
      const internal = fontFaceInternals.get(face);
      return internal && fontCaseless(internal.family) === key;
    });
    if (!familyFaces.length) continue;
    const selected = selectFontFacesForFamily(familyFaces, request);
    if (selected.length) {
      faces = selected;
      break;
    }
  }
  if (!faces.length) return null;
  const filtered = faces.filter((face) => {
    const internal = fontFaceInternals.get(face);
    return internal && faceCoversText(internal, text);
  });
  return { faces: filtered };
}
function serializeFontSourceEvidence(bytes, bodyBudget) {
  if (!bytes) return {};
  const sha256 = fontHash(bytes);
  if (bytes.length + bodyBudget.used <= FONT_FACE_EVIDENCE_MAX_TOTAL_BYTES) {
    bodyBudget.used += bytes.length;
    return { sha256, bytes: bytes.length, bodyBase64: bytes.toString('base64') };
  }
  return {
    sha256,
    bytes: bytes.length,
    bodyUnavailableReason: 'the bounded font evidence byte budget was exhausted',
  };
}
function fontFaceEvidence() {
  const bodyBudget = { used: 0 };
  return runtimeFontFaces
    .filter((internal) => internal.everAdded || internal.loadCalled)
    .map((internal) => {
      const binary = internal.sourceKind === 'binary' ? serializeFontSourceEvidence(internal.bytes, bodyBudget) : null;
      let loadedSource = null;
      if (internal.loadEvidence.source) {
        const source = internal.loadEvidence.source;
        loadedSource = {
          kind: source.sourceKind ?? 'binary',
          ...(source.url ? { url: source.url } : {}),
          ...(source.resolvedUrl ? { resolvedUrl: source.resolvedUrl } : {}),
          ...(source.file ? { file: source.file } : {}),
          ...(source.finalUrl ? { finalUrl: source.finalUrl } : {}),
          ...(source.contentType ? { contentType: source.contentType } : {}),
          ...(source.formatHint ? { formatHint: source.formatHint } : {}),
          ...(source.format ? { format: source.format } : {}),
        };
        if (source.sourceKind !== 'binary') {
          Object.assign(loadedSource, serializeFontSourceEvidence(source.bytes, bodyBudget));
        } else if (internal.bytes) {
          loadedSource.sha256 = fontHash(internal.bytes);
          loadedSource.bytes = internal.bytes.length;
        }
      }
      const text = internal.sourceText ?? '';
      return {
        id: `browserless-runtime-fontface/fontface-${String(internal.sequence).padStart(6, '0')}`,
        family: internal.family,
        style: internal.style,
        weight: internal.weight,
        stretch: internal.width,
        width: internal.width,
        unicodeRange: internal.unicodeRange,
        variant: internal.variant,
        featureSettings: internal.featureSettings,
        variationSettings: internal.variationSettings,
        display: internal.display,
        ascentOverride: internal.ascentOverride,
        descentOverride: internal.descentOverride,
        lineGapOverride: internal.lineGapOverride,
        sizeAdjust: internal.sizeAdjust,
        source: internal.sourceKind === 'binary'
          ? { kind: 'binary', ...binary }
          : {
              kind: 'css',
              text: text.length <= 256 * 1024 ? text : text.slice(0, 256 * 1024),
              textBytes: text.length,
              ...(text.length > 256 * 1024 ? { textTruncated: true } : {}),
            },
        ...(internal.sources ? { parsedSources: internal.sources.map((source) => ({ ...source })) } : {}),
        status: internal.status,
        everAdded: internal.everAdded,
        inFontSet: [...internal.sets].some((setInternal) => setInternal.documentSet),
        loadCalled: internal.loadCalled,
        load: {
          state: internal.loadEvidence.state,
          ...(internal.loadEvidence.reason ? { reason: internal.loadEvidence.reason } : {}),
          ...(internal.loadEvidence.errorName ? { errorName: internal.loadEvidence.errorName } : {}),
          ...(loadedSource ? { source: loadedSource } : {}),
          attempts: internal.loadEvidence.attempts.slice(0, FONT_FACE_MAX_SOURCES).map((attempt) => ({ ...attempt })),
        },
        ...(internal.provenance ? { provenance: internal.provenance } : {}),
      };
    });
}
function captureFontFaceProvenance() {
  const generated = captureGeneratedFrame();
  if (!generated) return null;
  const original = lookupOriginal(generated.file, generated.line, generated.column);
  return { generated, ...(original ? { original } : {}) };
}
function makeFontFacePromiseParts() {
  let resolve;
  let reject;
  const promise = new window.Promise((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}
class SandboxFontFace {
  constructor(family, source, descriptors = {}) {
    if (arguments.length < 2) throw new TypeError('FontFace requires family and source arguments');
    if (descriptors !== null && (typeof descriptors !== 'object')) throw new TypeError('FontFace descriptors must be an object');
    const parts = makeFontFacePromiseParts();
    const internal = {
      object: this,
      sequence: fontFaceSequence += 1,
      family: '',
      sourceKind: 'css',
      sourceText: null,
      bytes: null,
      sources: null,
      status: 'unloaded',
      promise: parts.promise,
      resolve: parts.resolve,
      reject: parts.reject,
      sets: new Set(),
      everAdded: false,
      loadCalled: false,
      loadEvidence: { state: 'not-called', attempts: [] },
      provenance: captureFontFaceProvenance(),
      style: '',
      weight: '',
      width: '',
      unicodeRange: '',
      variant: '',
      featureSettings: '',
      variationSettings: '',
      display: '',
      ascentOverride: '',
      descentOverride: '',
      lineGapOverride: '',
      sizeAdjust: '',
      matchUnicodeRanges: [[0, 0x10ffff]],
    };
    fontFaceInternals.set(this, internal);
    let syntaxFailure = null;
    const syntax = (parse) => {
      try {
        return parse();
      } catch (error) {
        if (!syntaxFailure) syntaxFailure = error;
        return '';
      }
    };
    internal.family = syntax(() => cssParseFamilyName(family));
    const binary = copyBufferSource(source);
    if (binary) {
      internal.sourceKind = 'binary';
      internal.bytes = binary;
    } else {
      internal.sourceKind = 'css';
      internal.sourceText = String(source);
      internal.sources = syntax(() => parseFontSrcList(internal.sourceText)) || null;
    }
    const values = descriptors ?? {};
    const widthInput = values.stretch !== undefined ? values.stretch : values.width;
    const initial = {
      style: values.style ?? 'normal',
      weight: values.weight ?? 'normal',
      width: widthInput ?? 'normal',
      unicodeRange: values.unicodeRange ?? 'U+0-10FFFF',
      variant: values.variant ?? 'normal',
      featureSettings: values.featureSettings ?? 'normal',
      variationSettings: values.variationSettings ?? 'normal',
      display: values.display ?? 'auto',
      ascentOverride: values.ascentOverride ?? 'normal',
      descentOverride: values.descentOverride ?? 'normal',
      lineGapOverride: values.lineGapOverride ?? 'normal',
      sizeAdjust: values.sizeAdjust ?? '100%',
    };
    for (const [name, value] of Object.entries(initial)) {
      if (name === 'unicodeRange') {
        const parsed = syntax(() => cssParseUnicodeRanges(value));
        if (parsed) {
          internal.unicodeRange = parsed.serialized;
          internal.matchUnicodeRanges = parsed.ranges;
        }
      } else {
        internal[name] = syntax(() => parseFontDescriptorValue(name, value));
      }
    }
    runtimeFontFaces.push(internal);
    if (syntaxFailure) {
      internal.status = 'error';
      internal.loadEvidence.state = 'error';
      internal.loadEvidence.errorName = 'SyntaxError';
      internal.loadEvidence.reason = syntaxFailure instanceof Error ? syntaxFailure.message : String(syntaxFailure);
      const rejection = syntaxFailure && syntaxFailure.name === 'SyntaxError'
        ? syntaxFailure
        : fontSyntaxError(internal.loadEvidence.reason);
      parts.reject(rejection);
      return;
    }
    recomputeFontFaceMatching(internal);
    if (internal.sourceKind === 'binary') {
      enqueueFontLoadingTask(() => {
        markFontFaceLoading(internal);
        enqueueFontLoadingTask(() => {
          const parsed = parseFontData(internal.bytes);
          if (parsed.ok) {
            completeFontFace(internal, {
              ok: true,
              source: { sourceKind: 'binary', bytes: internal.bytes, format: parsed.format },
            });
          } else {
            completeFontFace(internal, { ok: false, errorName: 'SyntaxError', reason: parsed.reason });
          }
        });
      });
    }
  }
  get family() { return fontFaceInternals.get(this).family; }
  set family(value) {
    const internal = fontFaceInternals.get(this);
    internal.family = cssParseFamilyName(value);
  }
  get style() { return fontFaceInternals.get(this).style; }
  set style(value) {
    const internal = fontFaceInternals.get(this);
    internal.style = parseFontDescriptorValue('style', value);
    recomputeFontFaceMatching(internal);
  }
  get weight() { return fontFaceInternals.get(this).weight; }
  set weight(value) {
    const internal = fontFaceInternals.get(this);
    internal.weight = parseFontDescriptorValue('weight', value);
    recomputeFontFaceMatching(internal);
  }
  get width() { return fontFaceInternals.get(this).width; }
  set width(value) {
    const internal = fontFaceInternals.get(this);
    internal.width = parseFontDescriptorValue('width', value);
    recomputeFontFaceMatching(internal);
  }
  get stretch() { return this.width; }
  set stretch(value) { this.width = value; }
  get unicodeRange() { return fontFaceInternals.get(this).unicodeRange; }
  set unicodeRange(value) {
    const internal = fontFaceInternals.get(this);
    const parsed = cssParseUnicodeRanges(value);
    internal.unicodeRange = parsed.serialized;
    internal.matchUnicodeRanges = parsed.ranges;
  }
  get variant() { return fontFaceInternals.get(this).variant; }
  set variant(value) { fontFaceInternals.get(this).variant = parseFontDescriptorValue('variant', value); }
  get featureSettings() { return fontFaceInternals.get(this).featureSettings; }
  set featureSettings(value) { fontFaceInternals.get(this).featureSettings = parseFontDescriptorValue('featureSettings', value); }
  get variationSettings() { return fontFaceInternals.get(this).variationSettings; }
  set variationSettings(value) { fontFaceInternals.get(this).variationSettings = parseFontDescriptorValue('variationSettings', value); }
  get display() { return fontFaceInternals.get(this).display; }
  set display(value) { fontFaceInternals.get(this).display = parseFontDescriptorValue('display', value); }
  get ascentOverride() { return fontFaceInternals.get(this).ascentOverride; }
  set ascentOverride(value) { fontFaceInternals.get(this).ascentOverride = parseFontDescriptorValue('ascentOverride', value); }
  get descentOverride() { return fontFaceInternals.get(this).descentOverride; }
  set descentOverride(value) { fontFaceInternals.get(this).descentOverride = parseFontDescriptorValue('descentOverride', value); }
  get lineGapOverride() { return fontFaceInternals.get(this).lineGapOverride; }
  set lineGapOverride(value) { fontFaceInternals.get(this).lineGapOverride = parseFontDescriptorValue('lineGapOverride', value); }
  get sizeAdjust() { return fontFaceInternals.get(this).sizeAdjust; }
  set sizeAdjust(value) { fontFaceInternals.get(this).sizeAdjust = parseFontDescriptorValue('sizeAdjust', value); }
  get status() { return fontFaceInternals.get(this).status; }
  get loaded() { return fontFaceInternals.get(this).promise; }
  load() {
    const internal = fontFaceInternals.get(this);
    internal.loadCalled = true;
    if (internal.loadEvidence.state === 'not-called') internal.loadEvidence.state = internal.status;
    if (!internal.sources || internal.status !== 'unloaded') return internal.promise;
    markFontFaceLoading(internal);
    enqueueFontLoadingTask(() => {
      if (internal.status !== 'loading') return;
      const outcome = chooseFontSource(internal);
      if (outcome.outcome === 'pending') {
        internal.loadEvidence.state = 'loading';
        internal.loadEvidence.reason = outcome.reason;
        return;
      }
      if (outcome.outcome === 'loaded') {
        const source = { ...outcome, sourceKind: outcome.sourceKind };
        delete source.outcome;
        enqueueFontLoadingTask(() => completeFontFace(internal, { ok: true, source }));
      } else {
        enqueueFontLoadingTask(() => completeFontFace(internal, {
          ok: false,
          errorName: 'NetworkError',
          reason: outcome.reason ?? 'no font source could be loaded',
        }));
      }
    });
    return internal.promise;
  }
}
function requireFontFace(face) {
  const internal = fontFaceInternals.get(face);
  if (!internal) throw new TypeError('FontFaceSet operation requires a FontFace object');
  return internal;
}
const FontFaceSetBase = window.EventTarget ?? class {};
class SandboxFontFaceSet extends FontFaceSetBase {
  constructor(initialFaces = []) {
    super();
    const parts = makeFontFacePromiseParts();
    const internal = {
      object: this,
      faces: new Set(),
      loadingFonts: [],
      loadedFonts: [],
      failedFonts: [],
      status: fontEnvironmentReady ? 'loaded' : 'loading',
      stuck: !fontEnvironmentReady,
      readyPromise: parts.promise,
      readyResolve: parts.resolve,
      readyFulfilled: false,
      documentSet: false,
    };
    fontFaceSetInternals.set(this, internal);
    allFontFaceSets.add(this);
    if (fontEnvironmentReady) queueMicrotask(() => {
      internal.readyFulfilled = true;
      parts.resolve(this);
    });
    if (initialFaces && typeof initialFaces[Symbol.iterator] === 'function') {
      for (const face of initialFaces) this.add(face);
    }
  }
  get [Symbol.toStringTag]() { return 'FontFaceSet'; }
  get size() { return fontFaceSetInternals.get(this).faces.size; }
  get status() { return fontFaceSetInternals.get(this).status; }
  get ready() { return fontFaceSetInternals.get(this).readyPromise; }
  add(face) {
    const internal = fontFaceSetInternals.get(this);
    const faceInternal = requireFontFace(face);
    if (internal.faces.has(face)) return this;
    internal.faces.add(face);
    faceInternal.sets.add(internal);
    faceInternal.everAdded = true;
    if (faceInternal.status === 'loading') {
      if (!internal.loadingFonts.length) switchFontSetLoading(internal);
      if (!internal.loadingFonts.includes(face)) internal.loadingFonts.push(face);
    }
    return this;
  }
  delete(face) {
    const internal = fontFaceSetInternals.get(this);
    const faceInternal = fontFaceInternals.get(face);
    if (!internal.faces.has(face)) return false;
    internal.faces.delete(face);
    faceInternal?.sets.delete(internal);
    for (const list of [internal.loadingFonts, internal.loadedFonts, internal.failedFonts]) {
      const index = list.indexOf(face);
      if (index >= 0) list.splice(index, 1);
    }
    if (!internal.loadingFonts.length && internal.status === 'loading') switchFontSetLoaded(internal);
    return true;
  }
  clear() {
    const internal = fontFaceSetInternals.get(this);
    for (const face of Array.from(internal.faces)) {
      internal.faces.delete(face);
      fontFaceInternals.get(face)?.sets.delete(internal);
    }
    internal.loadedFonts.length = 0;
    internal.failedFonts.length = 0;
    if (internal.loadingFonts.length) {
      internal.loadingFonts.length = 0;
      if (internal.status === 'loading') switchFontSetLoaded(internal);
    }
  }
  has(face) { return fontFaceSetInternals.get(this).faces.has(face); }
  forEach(callback, thisArg) {
    fontFaceSetInternals.get(this).faces.forEach((face) => callback.call(thisArg, face, face, this));
  }
  entries() { return fontFaceSetInternals.get(this).faces.entries(); }
  keys() { return fontFaceSetInternals.get(this).faces.keys(); }
  values() { return fontFaceSetInternals.get(this).faces.values(); }
  [Symbol.iterator]() { return this.values(); }
  check(font, text = ' ') {
    if (arguments.length < 1) throw new TypeError('FontFaceSet.check requires a font argument');
    const internal = fontFaceSetInternals.get(this);
    const matched = findMatchingFontFaces(internal, font, String(text));
    if (!matched) return true;
    return matched.faces.every((face) => fontFaceInternals.get(face)?.status === 'loaded');
  }
  load(font, text = ' ') {
    if (arguments.length < 1) throw new TypeError('FontFaceSet.load requires a font argument');
    const internal = fontFaceSetInternals.get(this);
    return new window.Promise((resolve, reject) => {
      enqueueFontLoadingTask(() => {
        let matched;
        try {
          matched = findMatchingFontFaces(internal, font, String(text));
        } catch (error) {
          reject(error);
          return;
        }
        enqueueFontLoadingTask(() => {
          const faces = matched?.faces ?? [];
          for (const face of faces) face.load();
          window.Promise.all(faces.map((face) => face.loaded)).then(resolve, reject);
        });
      });
    });
  }
}
function installFontLoading() {
  define('FontFace', SandboxFontFace);
  define('FontFaceSet', SandboxFontFaceSet);
  const documentFontFaceSet = new SandboxFontFaceSet();
  fontFaceSetInternals.get(documentFontFaceSet).documentSet = true;
  try {
    Object.defineProperty(window.document, 'fonts', {
      configurable: true,
      enumerable: true,
      get() {
        return documentFontFaceSet;
      },
    });
  } catch { /* document.fonts remains unavailable rather than fabricated */ }
  window.addEventListener('load', () => enqueueFontLoadingTask(completeFontEnvironment), { once: true });
  if (window.document.readyState !== 'loading') enqueueFontLoadingTask(completeFontEnvironment);
}
installFontLoading();

// Standard ephemeral in-memory IndexedDB API (IDBFactory / IDBKeyRange),
// parallel to jsdom's ephemeral localStorage and sessionStorage.
function installIndexedDb() {
  if (!window.indexedDB) {
    function idbKeyRank(key) {
      if (typeof key === 'number') return 0;
      if (key instanceof Date || key instanceof window.Date) return 1;
      if (typeof key === 'string') return 2;
      if (ArrayBuffer.isView(key) || key instanceof ArrayBuffer) return 3;
      if (Array.isArray(key)) return 4;
      return 5;
    }
    function idbCompareKeys(left, right) {
      const leftRank = idbKeyRank(left);
      const rightRank = idbKeyRank(right);
      if (leftRank !== rightRank) return leftRank < rightRank ? -1 : 1;
      if (leftRank === 0) return left === right ? 0 : (left < right ? -1 : 1);
      if (leftRank === 1) {
        const a = left.getTime();
        const b = right.getTime();
        return a === b ? 0 : (a < b ? -1 : 1);
      }
      if (leftRank === 2) return left === right ? 0 : (left < right ? -1 : 1);
      if (leftRank === 3) {
        const a = left instanceof ArrayBuffer ? new Uint8Array(left) : new Uint8Array(left.buffer, left.byteOffset, left.byteLength);
        const b = right instanceof ArrayBuffer ? new Uint8Array(right) : new Uint8Array(right.buffer, right.byteOffset, right.byteLength);
        const len = Math.min(a.length, b.length);
        for (let i = 0; i < len; i += 1) {
          if (a[i] !== b[i]) return a[i] < b[i] ? -1 : 1;
        }
        return a.length === b.length ? 0 : (a.length < b.length ? -1 : 1);
      }
      if (leftRank === 4) {
        const len = Math.min(left.length, right.length);
        for (let i = 0; i < len; i += 1) {
          const cmp = idbCompareKeys(left[i], right[i]);
          if (cmp !== 0) return cmp;
        }
        return left.length === right.length ? 0 : (left.length < right.length ? -1 : 1);
      }
      const a = String(left);
      const b = String(right);
      return a === b ? 0 : (a < b ? -1 : 1);
    }
    class SandboxIDBKeyRange {
      constructor(lower, upper, lowerOpen, upperOpen) {
        this.lower = lower;
        this.upper = upper;
        this.lowerOpen = Boolean(lowerOpen);
        this.upperOpen = Boolean(upperOpen);
      }
      includes(key) {
        if (this.lower !== undefined) {
          const cmp = idbCompareKeys(key, this.lower);
          if (cmp < 0 || (cmp === 0 && this.lowerOpen)) return false;
        }
        if (this.upper !== undefined) {
          const cmp = idbCompareKeys(key, this.upper);
          if (cmp > 0 || (cmp === 0 && this.upperOpen)) return false;
        }
        return true;
      }
      static only(value) {
        return new SandboxIDBKeyRange(value, value, false, false);
      }
      static lowerBound(lower, open = false) {
        return new SandboxIDBKeyRange(lower, undefined, open, true);
      }
      static upperBound(upper, open = false) {
        return new SandboxIDBKeyRange(undefined, upper, true, open);
      }
      static bound(lower, upper, lowerOpen = false, upperOpen = false) {
        return new SandboxIDBKeyRange(lower, upper, lowerOpen, upperOpen);
      }
    }
    if (!window.IDBKeyRange) define('IDBKeyRange', SandboxIDBKeyRange);

    const idbDatabases = new Map();
    const EventTargetBase = window.EventTarget ?? class {};
    function idbStringList(names) {
      const list = [...names];
      list.contains = (name) => list.includes(name);
      list.item = (index) => (index >= 0 && index < list.length ? list[index] : null);
      return list;
    }
    function idbClone(value) {
      try {
        return structuredClone(value);
      } catch {
        return value;
      }
    }
    function idbKeyFromPath(value, keyPath) {
      if (!keyPath || value === null || typeof value !== 'object') return undefined;
      if (Array.isArray(keyPath)) return keyPath.map((part) => idbKeyFromPath(value, part));
      let current = value;
      for (const segment of String(keyPath).split('.')) {
        if (current === null || typeof current !== 'object' || !(segment in current)) return undefined;
        current = current[segment];
      }
      return current;
    }
    function dispatchIdbEvent(target, type, properties = {}) {
      const event = new window.Event(type);
      for (const [prop, val] of Object.entries(properties)) {
        Object.defineProperty(event, prop, { value: val, enumerable: true, configurable: true });
      }
      const handler = target[`on${type}`];
      if (typeof handler === 'function') {
        const wrapper = (ev) => handler.call(target, ev);
        target.addEventListener(type, wrapper, { once: true });
      }
      target.dispatchEvent(event);
    }
    function makeIdbRequest(source = null, transaction = null) {
      const request = new EventTargetBase();
      request.result = undefined;
      request.error = null;
      request.source = source;
      request.transaction = transaction;
      request.readyState = 'pending';
      request.onsuccess = null;
      request.onerror = null;
      request.onupgradeneeded = null;
      request.onblocked = null;
      return request;
    }
    function idbMatchQuery(key, query) {
      if (query === undefined || query === null) return true;
      if (typeof query.includes === 'function') return query.includes(key);
      return idbCompareKeys(key, query) === 0;
    }
    class SandboxIDBObjectStore {
      constructor(storeData, transaction) {
        this._store = storeData;
        this.name = storeData.name;
        this.keyPath = storeData.keyPath;
        this.autoIncrement = storeData.autoIncrement;
        this.transaction = transaction;
      }
      get indexNames() {
        return idbStringList(this._store.indexes.keys());
      }
      _enqueue(fn) {
        const request = makeIdbRequest(this, this.transaction);
        this.transaction._pending += 1;
        queueMicrotask(() => {
          if (this.transaction._aborted) return;
          try {
            request.result = fn();
            request.readyState = 'done';
            dispatchIdbEvent(request, 'success');
          } catch (error) {
            request.error = error;
            request.readyState = 'done';
            dispatchIdbEvent(request, 'error');
          } finally {
            this.transaction._settleOne();
          }
        });
        return request;
      }
      _sortedEntries(query) {
        const entries = [...this._store.records.entries()]
          .filter(([key]) => idbMatchQuery(key, query))
          .sort(([a], [b]) => idbCompareKeys(a, b));
        return entries;
      }
      _resolveKey(value, explicitKey) {
        if (explicitKey !== undefined) return explicitKey;
        if (this.keyPath !== null && this.keyPath !== undefined) {
          const extracted = idbKeyFromPath(value, this.keyPath);
          if (extracted !== undefined) return extracted;
        }
        if (this.autoIncrement) {
          const next = this._store.nextKey;
          this._store.nextKey += 1;
          return next;
        }
        throw new window.DOMException('Key is required for object store without keyPath or autoIncrement', 'DataError');
      }
      get(query) {
        return this._enqueue(() => {
          const found = this._sortedEntries(query)[0];
          return found ? idbClone(found[1]) : undefined;
        });
      }
      getKey(query) {
        return this._enqueue(() => {
          const found = this._sortedEntries(query)[0];
          return found ? idbClone(found[0]) : undefined;
        });
      }
      getAll(query, count) {
        return this._enqueue(() => {
          const entries = this._sortedEntries(query);
          const sliced = count !== undefined ? entries.slice(0, count) : entries;
          return sliced.map(([, value]) => idbClone(value));
        });
      }
      getAllKeys(query, count) {
        return this._enqueue(() => {
          const entries = this._sortedEntries(query);
          const sliced = count !== undefined ? entries.slice(0, count) : entries;
          return sliced.map(([key]) => idbClone(key));
        });
      }
      count(query) {
        return this._enqueue(() => this._sortedEntries(query).length);
      }
      put(value, key) {
        return this._enqueue(() => {
          const resolvedKey = this._resolveKey(value, key);
          this._store.records.set(resolvedKey, idbClone(value));
          return resolvedKey;
        });
      }
      add(value, key) {
        return this._enqueue(() => {
          const resolvedKey = this._resolveKey(value, key);
          if (this._store.records.has(resolvedKey)) {
            throw new window.DOMException('Key already exists in the object store', 'ConstraintError');
          }
          this._store.records.set(resolvedKey, idbClone(value));
          return resolvedKey;
        });
      }
      delete(query) {
        return this._enqueue(() => {
          for (const [key] of this._sortedEntries(query)) {
            this._store.records.delete(key);
          }
          return undefined;
        });
      }
      clear() {
        return this._enqueue(() => {
          this._store.records.clear();
          return undefined;
        });
      }
      openCursor(query, direction = 'next') {
        const request = makeIdbRequest(this, this.transaction);
        this.transaction._pending += 1;
        const entries = this._sortedEntries(query);
        if (direction === 'prev' || direction === 'prevunique') entries.reverse();
        let index = 0;
        const step = () => {
          if (this.transaction._aborted) return;
          if (index < entries.length) {
            const [key, value] = entries[index];
            index += 1;
            request.result = {
              source: this,
              direction,
              key: idbClone(key),
              primaryKey: idbClone(key),
              value: idbClone(value),
              continue() { queueMicrotask(step); },
              advance(count) {
                index += Math.max(0, Number(count) - 1);
                queueMicrotask(step);
              },
            };
            request.readyState = 'done';
            dispatchIdbEvent(request, 'success');
          } else {
            request.result = null;
            request.readyState = 'done';
            dispatchIdbEvent(request, 'success');
            this.transaction._settleOne();
          }
        };
        queueMicrotask(step);
        return request;
      }
      openKeyCursor(query, direction = 'next') {
        return this.openCursor(query, direction);
      }
      createIndex(name, keyPath, options = {}) {
        const indexData = { name: String(name), keyPath, unique: Boolean(options?.unique), multiEntry: Boolean(options?.multiEntry) };
        this._store.indexes.set(indexData.name, indexData);
        return indexData;
      }
      deleteIndex(name) {
        this._store.indexes.delete(String(name));
      }
      index(name) {
        const found = this._store.indexes.get(String(name));
        if (!found) throw new window.DOMException(`Index '${name}' not found`, 'NotFoundError');
        return found;
      }
    }
    class SandboxIDBTransaction extends EventTargetBase {
      constructor(db, storeNames, mode) {
        super();
        this.db = db;
        this.mode = mode;
        this.objectStoreNames = idbStringList(storeNames);
        this.error = null;
        this.oncomplete = null;
        this.onerror = null;
        this.onabort = null;
        this._pending = 0;
        this._completed = false;
        this._aborted = false;
        queueMicrotask(() => {
          if (this._pending === 0) this._complete();
        });
      }
      objectStore(name) {
        const storeData = this.db._stores.get(String(name));
        if (!storeData) throw new window.DOMException(`Object store '${name}' not found`, 'NotFoundError');
        return new SandboxIDBObjectStore(storeData, this);
      }
      _settleOne() {
        this._pending -= 1;
        if (this._pending <= 0) {
          queueMicrotask(() => {
            if (this._pending <= 0) this._complete();
          });
        }
      }
      _complete() {
        if (this._completed || this._aborted) return;
        this._completed = true;
        dispatchIdbEvent(this, 'complete');
      }
      commit() {
        this._complete();
      }
      abort() {
        if (this._completed || this._aborted) return;
        this._aborted = true;
        dispatchIdbEvent(this, 'abort');
      }
    }
    class SandboxIDBDatabase extends EventTargetBase {
      constructor(name, version) {
        super();
        this.name = String(name);
        this.version = version;
        this._stores = new Map();
        this.onabort = null;
        this.onclose = null;
        this.onerror = null;
        this.onversionchange = null;
      }
      get objectStoreNames() {
        return idbStringList(this._stores.keys());
      }
      createObjectStore(name, options = {}) {
        const storeName = String(name);
        if (this._stores.has(storeName)) {
          throw new window.DOMException(`Object store '${storeName}' already exists`, 'ConstraintError');
        }
        const storeData = {
          name: storeName,
          keyPath: options?.keyPath ?? null,
          autoIncrement: Boolean(options?.autoIncrement),
          nextKey: 1,
          records: new Map(),
          indexes: new Map(),
        };
        this._stores.set(storeName, storeData);
        return new SandboxIDBObjectStore(storeData, new SandboxIDBTransaction(this, [storeName], 'versionchange'));
      }
      deleteObjectStore(name) {
        this._stores.delete(String(name));
      }
      transaction(storeNames, mode = 'readonly') {
        const names = Array.isArray(storeNames) ? storeNames.map(String) : [String(storeNames)];
        return new SandboxIDBTransaction(this, names, mode);
      }
      close() {}
    }
    const sandboxIndexedDB = {
      open(name, version) {
        const dbName = String(name);
        const request = makeIdbRequest();
        queueMicrotask(() => {
          const existing = idbDatabases.get(dbName);
          const oldVersion = existing ? existing.version : 0;
          const targetVersion = version === undefined ? (existing ? existing.version : 1) : Number(version);
          const needsUpgrade = !existing || targetVersion > existing.version;
          let db = existing;
          if (!db) {
            db = new SandboxIDBDatabase(dbName, targetVersion);
            idbDatabases.set(dbName, db);
          } else if (needsUpgrade) {
            db.version = targetVersion;
          }
          request.result = db;
          if (needsUpgrade) {
            request.transaction = new SandboxIDBTransaction(db, db.objectStoreNames, 'versionchange');
            dispatchIdbEvent(request, 'upgradeneeded', { oldVersion, newVersion: targetVersion });
            request.transaction = null;
          }
          request.readyState = 'done';
          dispatchIdbEvent(request, 'success');
        });
        return request;
      },
      deleteDatabase(name) {
        const dbName = String(name);
        const request = makeIdbRequest();
        queueMicrotask(() => {
          const existing = idbDatabases.get(dbName);
          const oldVersion = existing ? existing.version : 0;
          idbDatabases.delete(dbName);
          request.result = undefined;
          request.readyState = 'done';
          dispatchIdbEvent(request, 'success', { oldVersion, newVersion: null });
        });
        return request;
      },
      databases() {
        return window.Promise.resolve(
          [...idbDatabases.values()].map((db) => ({ name: db.name, version: db.version })),
        );
      },
      cmp(first, second) {
        return idbCompareKeys(first, second);
      },
    };
    define('indexedDB', sandboxIndexedDB);
  }
}
installIndexedDb();
function xpath(element) {
  const parts = [];
  let current = element;
  while (current && current.nodeType === 1) {
    let index = 1;
    let sibling = current.previousElementSibling;
    while (sibling) {
      if (sibling.localName === current.localName) index += 1;
      sibling = sibling.previousElementSibling;
    }
    parts.unshift(`${current.localName}[${index}]`);
    current = current.parentElement;
  }
  return `/${parts.join('/')}`;
}
function countDocumentElements() {
  let count = 0;
  const visit = (element) => {
    count += 1;
    for (const child of element.children) visit(child);
  };
  for (const child of window.document.documentElement.children) visit(child);
  return count;
}
function serializeMediaEvidence() {
  const images = [];
  const seen = new Set();
  const add = (element) => {
    if (seen.has(element)) return;
    seen.add(element);
    const connected = element.isConnected;
    const image = serializedImageEvidence(element);
    if (image) images.push({ xpath: connected ? xpath(element) : null, ...image });
  };
  const visit = (element) => {
    if (element.localName === 'img') add(element);
    for (const child of element.children) visit(child);
  };
  for (const child of window.document.documentElement.children) visit(child);
  for (const element of trackedImages) add(element);
  return { images };
}

// Form controls keep their live state in IDL properties that are not reflected to content
// attributes (HTML: the value, checkedness and selectedness of input, textarea, select and
// option). The settled tree records that state as observed facts. Each field also says
// where it comes from: `markup` when the element's own serialized markup, parsed fresh,
// yields the same state, and `property` when only the live IDL property shows it.
const markupTwins = new WeakMap();
function markupTwin(element) {
  if (markupTwins.has(element)) return markupTwins.get(element);
  let twin = null;
  try {
    twin = JSDOM.fragment(element.outerHTML).firstElementChild ?? null;
  } catch {
    twin = null;
  }
  markupTwins.set(element, twin);
  return twin;
}
function controlField(value, markupValue) {
  return { value, source: markupValue === value ? 'markup' : 'property' };
}
function ownerSelect(option) {
  const parent = option.parentElement;
  if (parent instanceof window.HTMLSelectElement) return parent;
  if (parent instanceof window.HTMLOptGroupElement && parent.parentElement instanceof window.HTMLSelectElement) {
    return parent.parentElement;
  }
  return null;
}
function formControlState(node) {
  if (node instanceof window.HTMLInputElement) {
    const twin = markupTwin(node);
    const type = node.type;
    const control = {};
    if (type === 'checkbox' || type === 'radio') {
      control.checked = controlField(node.checked, twin?.checked);
      if (type === 'checkbox') control.indeterminate = controlField(node.indeterminate, false);
    } else if (type !== 'file') {
      control.value = controlField(node.value, twin?.value);
    }
    return control;
  }
  if (node instanceof window.HTMLTextAreaElement) {
    return { value: controlField(node.value, markupTwin(node)?.value) };
  }
  if (node instanceof window.HTMLSelectElement) {
    return { selectedIndex: controlField(node.selectedIndex, markupTwin(node)?.selectedIndex) };
  }
  if (node instanceof window.HTMLOptionElement) {
    const select = ownerSelect(node);
    if (!select) return undefined;
    const twinOption = markupTwin(select)?.options?.[node.index];
    return { selected: controlField(node.selected, twinOption?.selected) };
  }
  return undefined;
}

function serializationTimeState(node, insertedByTimer, exactTimeState) {
  // A subtree a late callback inserted is time-dependent as a whole; an element whose
  // attributes or text it changed is time-dependent itself. A never-settled document has no
  // quiet settle time, so every observed timer or animation-frame mutation is dependent on
  // where the drain bound stopped that unfinished timeline.
  const neverSettled = settleTime === null && virtualTimers.size > 0;
  const inserted = !exactTimeState && (insertedByTimer
    || timeInsertedNodes.has(node)
    || (neverSettled && timerInsertedNodes.has(node)));
  const timeDependent = !exactTimeState && (inserted
    || timeMutatedElements.has(node)
    || (neverSettled && timerMutatedElements.has(node)));
  return { inserted, timeDependent };
}

function serializeShadowNode(node, insertedByTimer = false, exactTimeState = false, nodePath = '', pathByNode = new Map()) {
  if (node.nodeType === 3) {
    return { kind: 'text', value: node.nodeValue ?? '' };
  }
  if (node.nodeType !== 1) return null;
  const { inserted, timeDependent } = serializationTimeState(node, insertedByTimer, exactTimeState);
  const attrs = {};
  for (const attr of node.attributes) attrs[attr.name] = attr.value;
  if (nodePath) pathByNode.set(node, nodePath);
  const ordinals = new Map();
  return {
    kind: 'element',
    tag: node.localName,
    attributes: attrs,
    control: formControlState(node),
    popover: popoverSupport.serializableState(node),
    shadowPath: nodePath,
    shadowBoundary: shadowBoundary(node, inserted, exactTimeState),
    timeDependent: timeDependent || undefined,
    scriptEffects: scriptEffectNames(node),
    children: [...node.childNodes].map((child, childIndex) => {
      let path = '';
      if (child.nodeType === 1) {
        const tag = child.localName;
        const index = (ordinals.get(tag) ?? 0) + 1;
        ordinals.set(tag, index);
        path = `${nodePath}/${tag}[${index}]`;
      }
      const serialized = serializeShadowNode(child, inserted, exactTimeState, path, pathByNode);
      if (serialized) serialized.childIndex = childIndex;
      return serialized;
    }).filter(Boolean),
  };
}

function serializeNode(node, insertedByTimer = false, exactTimeState = false, nodePath = xpath(node)) {
  if (node.nodeType === 3) {
    return { kind: 'text', value: node.nodeValue ?? '' };
  }
  if (node.nodeType !== 1) return null;
  const { inserted, timeDependent } = serializationTimeState(node, insertedByTimer, exactTimeState);
  const attrs = {};
  for (const attr of node.attributes) attrs[attr.name] = attr.value;
  // The record of a missing answer is diagnostic, not part of the document.
  // Keep it in settled reports without making the next identical DOM hash differ.
  const measurementReadsForNode = capturingReadTime ? undefined : unresolvedMeasurementElements.get(node);
  if (!capturingReadTime && dimensionWrites.length && attrs.style) {
    const writes = writesByStyle.get(node.style);
    if (writes) for (const row of writes) row.snapshotXpath = nodePath;
  }
  // Index each sibling list once. Rewalking all previous siblings for
  // every child makes wide tables quadratic. Only elements consume ordinals.
  const ordinals = new Map();
  const boundary = shadowBoundary(node, inserted, exactTimeState);
  let emitted = 0;
  return {
    kind: 'element',
    tag: node.localName,
    attributes: attrs,
    control: formControlState(node),
    popover: popoverSupport.serializableState(node),
    scroll: snapshotScroll(node),
    xpath: nodePath,
    shadowBoundary: boundary,
    shippedXpath: shippedPaths.get(node),
    measurement: measurementReadsForNode ? { status: 'unresolved', reads: measurementReadsForNode } : undefined,
    provenance: documentElementProvenance(node),
    timeDependent: timeDependent || undefined,
    scriptEffects: scriptEffectNames(node),
    children: [...node.childNodes].map((child, childIndex) => {
      let serialized;
      if (child.nodeType !== 1) {
        serialized = serializeNode(child, inserted, exactTimeState, '');
      } else {
        const tag = child.localName;
        const index = (ordinals.get(tag) ?? 0) + 1;
        ordinals.set(tag, index);
        serialized = serializeNode(child, inserted, exactTimeState, `${nodePath}/${tag}[${index}]`);
      }
      // Ordinary live layout already carries the child order in the array.
      // Preserve gaps, all shadow projection indices and all published evidence.
      if (serialized) {
        if (!capturingReadTime || boundary || childIndex !== emitted) serialized.childIndex = childIndex;
        emitted++;
      }
      return serialized;
    }).filter(Boolean),
  };
}
function serializeDocumentTree(exactTimeState = false) {
  for (const row of dimensionWrites) delete row.snapshotXpath;
  resetShadowNodeBudget();
  return serializeNode(window.document.documentElement, false, exactTimeState);
}

function stylesheetMedia(sheet, owner) {
  const value = sheet?.media?.mediaText ?? owner?.getAttribute('media') ?? '';
  return String(value ?? '');
}

function cssomStylesheetText(sheet) {
  if (!sheet) return { status: 'unreadable', reason: 'jsdom did not expose a CSSStyleSheet object' };
  let rules;
  try {
    rules = sheet.cssRules;
  } catch (error) {
    return { status: 'unreadable', reason: `cssRules is unavailable: ${error instanceof Error ? error.message : String(error)}` };
  }
  if (!rules) return { status: 'unreadable', reason: 'cssRules is null' };
  try {
    const parts = [...rules].map((rule) => rule.cssText);
    // `@import` rules stay in the serialized text; expansion resolves them against the
    // remote stylesheet input or keeps the sheet unknown.
    return { status: 'readable', cssText: parts.join('\n'), ruleCount: parts.length };
  } catch (error) {
    return { status: 'unreadable', reason: `cssRules could not be serialized: ${error instanceof Error ? error.message : String(error)}` };
  }
}

// CSSOM serialization is lossy: jsdom merges some longhand pairs into names that are not
// CSS properties. A style element's own text is the lossless source of its rules unless
// the sheet was changed through CSSOM (cssomModifiedSheets). SVG style elements are
// stylesheets even where jsdom exposes no CSSStyleSheet object for them.
function styleElementText(node) {
  let text;
  try {
    text = node.textContent;
  } catch (error) {
    return { status: 'unreadable', reason: `style element text could not be observed: ${error instanceof Error ? error.message : String(error)}` };
  }
  if (typeof text !== 'string') return { status: 'unreadable', reason: 'style element textContent is not observable text' };
  return { status: 'readable', cssText: text };
}

function styleElementEvidence(node, sheet) {
  const evidence = cssomStylesheetText(sheet);
  const text = styleElementText(node);
  if (text.status !== 'readable') return text;
  if (!sheet || !cssomModifiedSheets.has(sheet)) {
    return {
      status: 'readable',
      cssText: text.cssText,
      ruleCount: evidence.ruleCount,
      unsupportedReason: evidence.unsupportedReason,
      source: 'element-text',
    };
  }
  if (evidence.status === 'readable') return evidence;
  return {
    ...evidence,
    reason: `${evidence.reason}; the sheet was modified through CSSOM, so the element text is not evidence of its current rules`,
  };
}

function declaredStylesheetText(href) {
  if (!href) return null;
  for (const candidate of [href, new URL(href, baseUrl).href]) {
    const entry = resourceEntry(candidate);
    if (entry && typeof entry === 'object' && typeof entry.body === 'string') return entry.body;
  }
  return null;
}

function linkedStylesheetEvidence(node, sheet) {
  if (cssomModifiedSheets.has(sheet)) return cssomStylesheetText(sheet);
  const href = node.getAttribute('href') ?? '';
  const file = href ? resolveLocal(href) : null;
  if (file) {
    const decision = stylesheetResponseDecision(file, new URL(href, baseUrl).href, node.ownerDocument);
    if (decision.outcome === 'refused') {
      return { status: 'failed', source: 'local-file', file, contentType: decision.contentType, reason: decision.reason };
    }
    if (decision.outcome === 'unknown') {
      return { status: 'unreadable', source: 'local-file', file, contentType: decision.contentType, reason: decision.reason };
    }
    try {
      return {
        status: 'readable', source: 'local-file', file, contentType: decision.contentType,
        cssText: readArtifact(file, 'utf8'),
      };
    } catch (error) {
      return { status: 'unreadable', source: 'local-file', file, reason: `local stylesheet could not be read: ${error instanceof Error ? error.message : String(error)}` };
    }
  }
  const declared = declaredStylesheetText(href);
  if (declared !== null) return { status: 'readable', source: 'declared-resource', cssText: declared };
  const exact = resourceEntry(href) ?? resourceEntry(new URL(href, baseUrl).href);
  if (exact === 'failed') return { status: 'failed', source: 'declared-resource', reason: 'declared stylesheet resource failed' };
  const remote = href ? remoteResourceEntry(href) : undefined;
  if (remote) {
    const absolute = new URL(href, baseUrl).href;
    const decision = remoteStylesheetDecision(remote, absolute);
    if (decision.outcome === 'accepted') {
      return {
        status: 'readable', source: 'remote-resource', contentType: decision.contentType,
        finalUrl: remote.finalUrl, sha256: remote.sha256, cssText: remote.body,
      };
    }
    if (decision.outcome === 'refused') {
      return { status: 'failed', source: 'remote-resource', contentType: decision.contentType, reason: decision.reason };
    }
    return {
      status: 'unreadable', source: 'remote-resource',
      ...(decision.contentType !== undefined ? { contentType: decision.contentType } : {}),
      reason: decision.reason,
    };
  }
  let remoteHref = false;
  try {
    const url = new URL(href, baseUrl);
    remoteHref = (url.protocol === 'http:' || url.protocol === 'https:') && url.origin !== new URL(baseUrl).origin;
  } catch { /* an invalid href is reported below */ }
  if (remoteHref) {
    return {
      status: 'unreadable', source: sheet ? 'cssom' : 'unavailable-resource',
      reason: 'remote stylesheet link was not read: dui reads the remote stylesheets that the initial document links or imports',
    };
  }
  return {
    status: 'unreadable', source: sheet ? 'cssom' : 'unavailable-resource',
    reason: 'stylesheet link does not resolve to a readable local artifact or declared resource',
  };
}

function collectStylesheets() {
  const out = [];
  const owners = [...window.document.querySelectorAll('style, link')].filter((node) => stylesheetOwner(node));
  owners.forEach((node, index) => {
    const kind = node.localName;
    const sheet = node.sheet ?? [...window.document.styleSheets].find((candidate) => candidate.ownerNode === node) ?? null;
    const evidence = kind === 'link' ? linkedStylesheetEvidence(node, sheet) : styleElementEvidence(node, sheet);
    const initialEvidence = initialStyleEvidence.get(node);
    const initial = initialStylesheetOwners.has(node);
    const disabled = Boolean(sheet?.disabled ?? node.disabled);
    const runtimeModified = Boolean(initial && (
      cssomModifiedSheets.has(sheet)
      || initialStylesheetOwners.get(node) !== disabled
      || (kind === 'style' && initialEvidence && initialEvidence.cssText !== evidence.cssText)
    ));
    out.push({
      order: index,
      kind,
      href: kind === 'link' ? (node.getAttribute('href') ?? '') : undefined,
      resolvedHref: kind === 'link' && node.getAttribute('href') ? new URL(node.getAttribute('href'), baseUrl).href : undefined,
      ownerXpath: xpath(node),
      media: stylesheetMedia(sheet, node),
      disabled,
      initial,
      runtimeModified,
      initialCssText: initialEvidence?.cssText,
      initialText: initialEvidence?.textContent,
      ...(initialEvidence?.baseURI === node.baseURI && node.baseURI === baseUrl
        ? { usesDocumentUrl: true } : {}),
      sourceStartByte: initialEvidence?.sourceStartByte,
      sourceEndByte: initialEvidence?.sourceEndByte,
      ...evidence,
    });
  });
  let adopted = [];
  try {
    adopted = Array.from(window.document.adoptedStyleSheets ?? []);
  } catch (error) {
    out.push({
      order: owners.length,
      kind: 'adopted',
      status: 'unreadable',
      reason: `adoptedStyleSheets is unreadable: ${error instanceof Error ? error.message : String(error)}`,
    });
    return out;
  }
  adopted.forEach((sheet, index) => {
    const evidence = cssomStylesheetText(sheet);
    out.push({
      order: owners.length + index,
      kind: 'adopted',
      media: stylesheetMedia(sheet, null),
      disabled: Boolean(sheet?.disabled),
      initial: false,
      ...evidence,
    });
  });
  return out;
}

const moduleCache = new Map();
const moduleRecords = new WeakMap();
function asFileUrl(file) {
  return pathToFileURL(file).href;
}
function asWebUrl(file) {
  const normalized = path.normalize(file);
  if (insideRoot(normalized)) {
    const relative = path.relative(assetPrefix ? rootReal : root, normalized).split(path.sep).map(encodeURIComponent).join('/');
    return new URL((assetPrefix ?? '/') + relative, baseUrl).href;
  }
  throw new Error('module URL lies outside the artifact root');
}
function resolveSpecifier(specifier, referrerFile, moduleRole = 'dependency') {
  if (assetPrefix) {
    const referrer = referrerFile && referrerFile !== path.resolve(htmlPath)
      ? asWebUrl(referrerFile) : window.document.baseURI || baseUrl;
    if (!/^(?:\.{1,2}\/|\/|https?:)/.test(specifier) || specifier.includes('\\')) {
      throw moduleLoadError('unsupported mounted module specifier');
    }
    const url = new URL(specifier, referrer);
    const file = !url.search && !url.hash && mountedAsset(url, moduleRole);
    if (!file) throw moduleLoadError('module unavailable under the declared asset prefix');
    return file;
  }
  if (specifier.startsWith('file:')) {
    try { return fileURLToPath(specifier); } catch { return specifier; }
  }
  if (/^(node:|https?:|data:|blob:)/.test(specifier)) return specifier;
  if (specifier.startsWith('/')) return path.join(root, specifier);
  const base = referrerFile ? path.dirname(referrerFile) : root;
  return path.resolve(base, specifier);
}
function resolveHtmlModuleSpecifier(specifier, htmlFile) {
  const direct = resolveSpecifier(specifier, htmlFile);
  if (!/^(node:|https?:|data:|blob:)/.test(direct)) {
    const file = path.normalize(direct);
    if (insideRoot(file) && existsSync(file)) return direct;
  }
  try {
    const url = new URL(specifier, baseUrl);
    if (url.origin === new URL(baseUrl).origin) return path.join(root, decodeURIComponent(url.pathname));
  } catch { /* fall through to the direct resolution error */ }
  return direct;
}
function instantiateResolvedModule(resolved) {
  if (assetPrefix) return instantiateModule(asWebUrl(resolved));
  const file = path.normalize(resolved);
  if (!/^(node:|https?:|data:|blob:)/.test(resolved) && insideRoot(file)) {
    return instantiateModule(`/${path.relative(root, file).split(path.sep).join('/')}`);
  }
  return instantiateModule(resolved);
}
function moduleRequestSpecifier(request) {
  return typeof request === 'string' ? request : request.specifier;
}
function registerModule(file, mod) {
  const record = { file, mod, dependencies: new Map(), linkPromise: null, evalPromise: null };
  moduleCache.set(file, record);
  moduleRecords.set(mod, record);
  return record;
}
// An import resolved to an absolute file can also lack a referrer. Only
// the document entry loop can designate a request as an entry.
function instantiateModule(specifier, referrerFile = null, role = 'dependency') {
  const resolved = resolveSpecifier(specifier, referrerFile, role);
  if (/^(node:|https?:|data:|blob:)/.test(resolved)) throw new Error(`unsupported external module ${resolved}`);
  const file = path.normalize(resolved);
  const cached = moduleCache.get(file);
  if (cached) return cached.mod;
  if (!insideRoot(file) || !existsSync(file)) throw moduleFileError(file, role);
  if (/\.css($|\?)/.test(file)) {
    const mod = new vm.SourceTextModule('export default {};', { context, identifier: asFileUrl(file) });
    registerModule(file, mod);
    return mod;
  }
  const source = readArtifact(file, 'utf8');
  const mod = new vm.SourceTextModule(source, {
    context,
    identifier: asFileUrl(file),
    initializeImportMeta(meta) {
      // VM identifiers are private filesystem keys. Built client code resolves
      // assets against the public module URL, including at nested routes.
      meta.url = asWebUrl(file);
      meta.resolve = (spec) => {
        const r = resolveSpecifier(spec, file);
        return /^[a-z]+:/.test(r) ? r : asWebUrl(r);
      };
    },
    importModuleDynamically: async (spec, _referencingModule) => loadDynamicModule(spec, file),
  });
  const record = registerModule(file, mod);
  for (const request of mod.moduleRequests) {
    const childSpecifier = moduleRequestSpecifier(request);
    record.dependencies.set(childSpecifier, instantiateModule(childSpecifier, file));
  }
  return mod;
}
function dependencyFor(specifier, referencingModule, fallbackRecord) {
  const record = moduleRecords.get(referencingModule) ?? fallbackRecord;
  const dependency = record?.dependencies.get(specifier);
  if (!dependency) throw new Error(`module dependency was not instantiated: ${specifier}`);
  return dependency;
}
// Linking one root also links its static dependencies, even when those
// records have no linkPromise of their own. Let that graph finish before
// starting another root. Never queue evaluation: it can await a nested import.
let linkTail = Promise.resolve();
function linkRegisteredModule(record) {
  if (!record) throw new Error('module dependency was not instantiated');
  if (!record.linkPromise) {
    record.linkPromise = linkTail.then(async () => {
      if (record.mod.status === 'unlinked') {
        await record.mod.link((specifier, referencingModule) =>
          dependencyFor(specifier, referencingModule, record),
        );
      }
      if (record.mod.status === 'errored') throw record.mod.error;
      return record.mod;
    });
    // A rejection belongs to this graph, not the next independent request.
    linkTail = record.linkPromise.then(() => {}, () => {});
  }
  return record.linkPromise;
}
function linkModule(mod) {
  return linkRegisteredModule(moduleRecords.get(mod));
}
function evaluateRegisteredModule(record) {
  if (!record) throw new Error('module dependency was not instantiated');
  if (record.mod.status === 'evaluated') return Promise.resolve(record.mod);
  if (!record.evalPromise) {
    record.evalPromise = record.mod.evaluate();
  }
  return record.evalPromise;
}
function evaluateModule(mod) {
  return evaluateRegisteredModule(moduleRecords.get(mod));
}
async function finishDynamicModule(dynamic) {
  // Node's vm implementation exposes instantiated-but-not-yet-evaluated hoisted
  // exports if the callback only links the module, and throws ERR_VM_MODULE_STATUS
  // if a concurrent dynamic import returns a module that is still linking.
  // Share both link and evaluate promises across concurrent importers.
  if (dynamic.status === 'unlinked' || dynamic.status === 'linking') await linkModule(dynamic);
  if (dynamic.status === 'linked' || dynamic.status === 'evaluating') await evaluateModule(dynamic);
  return dynamic;
}
async function loadDynamicModule(spec, referrerFile) {
  // import(new URL("./chunk.js", import.meta.url)) now supplies a web URL.
  // Resolve only same-origin build files through the normal local module loader.
  if (/^https?:/.test(spec)) {
    const url = new URL(spec);
    if (!url.username && !url.password && !url.search && !url.hash &&
        url.origin === new URL(baseUrl).origin) {
      return finishDynamicModule(instantiateResolvedModule(resolveHtmlModuleSpecifier(spec, referrerFile)));
    }
  }
  return finishDynamicModule(instantiateModule(spec, referrerFile));
}
async function loadDynamicHtmlModule(spec, htmlFile) {
  return finishDynamicModule(instantiateResolvedModule(resolveHtmlModuleSpecifier(spec, htmlFile)));
}
async function linkInlineModule(mod, referrerFile) {
  const dependencies = new Map();
  for (const request of mod.moduleRequests) {
    const childSpecifier = moduleRequestSpecifier(request);
    dependencies.set(childSpecifier, instantiateModule(childSpecifier, referrerFile));
  }
  const inlineRecord = { file: referrerFile, mod, dependencies, linkPromise: null, evalPromise: null };
  moduleRecords.set(mod, inlineRecord);
  await linkRegisteredModule(inlineRecord);
}

const executedScripts = new WeakSet();
const documentScriptFailures = [];
const documentScriptCounts = { inline: 0, external: 0, deferred: 0 };
function runWithCurrentScript(script, source, filename, recorded = false) {
  const ownCurrentScript = Object.getOwnPropertyDescriptor(window.document, 'currentScript');
  Object.defineProperty(window.document, 'currentScript', {
    configurable: true,
    get: () => script,
  });
  try {
    return vm.runInContext(source, context, {
      filename,
      importModuleDynamically: async (spec) => {
        if (recorded) {
          documentScriptFailures.push({ type: 'external-script-unavailable', reason: 'script-import-unproven' });
          throw new TypeError('Recorded classic scripts cannot import modules');
        }
        return loadDynamicHtmlModule(spec, filename);
      },
    });
  } finally {
    if (ownCurrentScript) Object.defineProperty(window.document, 'currentScript', ownCurrentScript);
    else delete window.document.currentScript;
  }
}
function executeInlineScript(script, source = null) {
  if (executedScripts.has(script)) return;
  if (!executableClassicScript(script)) return;
  executedScripts.add(script);
  try {
    runWithCurrentScript(script, source ?? script.textContent ?? '', path.resolve(htmlPath));
    if (documentScriptsMode) documentScriptCounts.inline += 1;
  } catch (error) {
    const serialized = serializeError(error, { type: 'script-error' });
    errors.push(serialized);
    if (documentScriptsMode) documentScriptFailures.push({ ...serialized, type: 'inline-script-error' });
  }
}
function executeExternalClassicScript(script, initialUrl, recorded, deferred = false) {
  if (executedScripts.has(script) || !executableClassicScript(script)) return;
  executedScripts.add(script);
  const src = script.getAttribute('src') ?? '';
  const base = initialUrl === undefined ? null : window.document.querySelector('base[href]');
  const url = classicScriptUrl(script, base, window, baseUrl);
  if (documentScriptsMode && initialUrl !== undefined && url?.href !== initialUrl) {
    documentScriptFailures.push({ type: 'external-script-unavailable', reason: 'script-url-changed' });
    return;
  }
  if (!url || url.username || url.password ||
      (recorded ? url.href !== recorded.href : url.origin !== new URL(baseUrl).origin)) {
    network.pending.push({ url: src, type: 'script', source: 'unavailable' });
    documentScriptFailures.push({ type: 'external-script-unavailable', src, reason: 'not-same-origin' });
    return;
  }
  const file = recorded ? url.href : resolveLocal(url.href, documentScriptsMode);
  if (!file) {
    network.pending.push({ url: url.href, type: 'script', source: 'unavailable' });
    documentScriptFailures.push({ type: 'external-script-unavailable', src, reason: 'no-local-artifact-file' });
    return;
  }
  try {
    let source = recorded?.source;
    if (deferred) {
      const bytes = readArtifact(file);
      checkIntegrity(bytes, script.getAttribute('integrity'));
      source = new TextDecoder('utf-8', { fatal: true }).decode(bytes);
    }
    network.answered.push(recorded
      ? { url: url.href, type: 'script', source: 'recorded-script', sha256: recorded.sha256 }
      : { url: url.href, type: 'script', source: 'local-file', file });
    runWithCurrentScript(script, source ?? readArtifact(file, 'utf8'), file, !!recorded);
    if (deferred) documentScriptCounts.deferred += 1;
    documentScriptCounts.external += 1;
  } catch (error) {
    const serialized = serializeError(error, { type: 'script-error', src });
    errors.push(serialized);
    documentScriptFailures.push({ ...serialized, type: 'external-script-error' });
  }
}
function readScriptRecord(name, limit) {
  const dir = path.join(rootReal, 'dui-scripts');
  const file = path.join(dir, name);
  if (!lstatSync(dir).isDirectory() || realpathSync(file) !== file) throw new Error('script-path');
  const info = lstatSync(file);
  if (!info.isFile() || info.size > limit) throw new Error('script-size');
  const bytes = readArtifact(file);
  if (bytes.length !== info.size) throw new Error('script-size');
  return bytes;
}
// The sandbox finishes loading the shipped DOM and local CSS before guest
// execution. One virtual readiness sequence covers every execution mode:
// parser-blocking classics run at `loading`, deferred classics and module
// scripts share one document-ordered queue at `interactive`, and readiness
// then progresses through DOMContentLoaded, `complete`, window load and
// pageshow. Each task boundary drains guest microtasks without advancing
// virtual timers. The parser is not streamed: an asynchronous script runs in
// document order after DOMContentLoaded, before the load event.
const lifecycleEvidence = { phases: [], events: [] };
const lifecycleScriptAttributes = ['src', 'type', 'async', 'defer', 'nomodule', 'crossorigin',
  'charset', 'integrity', 'attributionsrc'];
function lifecycleScriptSignature(script) {
  return JSON.stringify(lifecycleScriptAttributes.map(name => script.getAttribute(name)));
}
function instantiateInlineDocumentModule(source, index) {
  const identifier = `${asFileUrl(path.resolve(htmlPath))}#inline-module-${index}`;
  return new vm.SourceTextModule(source, {
    context,
    identifier,
    initializeImportMeta(meta) {
      meta.url = window.document.baseURI || baseUrl;
      meta.resolve = (spec) => {
        const resolved = resolveSpecifier(spec, path.resolve(htmlPath));
        return /^[a-z]+:/.test(resolved) ? resolved : asWebUrl(resolved);
      };
    },
    importModuleDynamically: async (spec) => loadDynamicHtmlModule(spec, path.resolve(htmlPath)),
  });
}
// A module evaluation never blocks the document queue: a top-level await
// continuation settles on its own input, as it does in a browser. A
// synchronous failure is readable from the module status at once; a later
// rejection is still surfaced instead of dropped.
function evaluateDocumentModule(mod) {
  const record = moduleRecords.get(mod);
  if (!record) throw new Error('module dependency was not instantiated');
  if (record.mod.status === 'evaluated') return;
  if (!record.evalPromise) {
    record.evalPromise = Promise.resolve(record.mod.evaluate());
    record.evalPromise.then(null, (error) => {
      if (!moduleError) setModuleError(serializeError(error, { type: 'module-error' }));
    });
  }
  if (record.mod.status === 'errored') throw record.mod.error;
}
function documentLifecyclePlan() {
  const scripts = [...window.document.querySelectorAll('script')];
  const base = window.document.querySelector('base[href]');
  const scriptBase = window.document.baseURI || baseUrl;
  // Earlier scripts can change the base or a later src. Never substitute a
  // different file for the static document input that passed preflight.
  const initialUrls = new Map();
  const entries = [];
  let moduleIndex = 0;
  for (const script of scripts) {
    const isModule = script.getAttribute('type')?.trim().toLowerCase() === 'module';
    const classic = !isModule && executableClassicScript(script);
    const kind = isModule ? 'module' : classic ? 'classic' : 'data';
    const external = script.hasAttribute('src');
    // Scheduling attributes have no effect on inline classics. Modules are
    // deferred unless asynchronous; asynchronous classic order is unproven.
    let scheduling = 'skip';
    if (kind === 'module') {
      scheduling = script.hasAttribute('async') ? 'async' : 'deferred';
    } else if (kind === 'classic') {
      if (!external) scheduling = 'parser';
      else if (script.hasAttribute('async')) scheduling = 'async';
      else if (script.hasAttribute('defer')) scheduling = 'deferred';
      else scheduling = 'parser';
    }
    let initialUrl = null;
    if (kind === 'classic' && external) {
      initialUrl = classicScriptUrl(script, base, window, baseUrl)?.href ?? null;
      initialUrls.set(script, initialUrl);
    }
    entries.push({
      script,
      kind,
      scheduling,
      external,
      signature: lifecycleScriptSignature(script),
      inlineSource: external ? null : (script.textContent ?? ''),
      initialUrl,
      moduleSrc: kind === 'module' && external
        ? new URL(script.getAttribute('src'), scriptBase)[assetPrefix ? 'href' : 'pathname']
        : null,
      moduleIndex: kind === 'module' ? moduleIndex++ : -1,
    });
  }
  let responses;
  if (documentScriptsMode && state._duiRecordedScripts) {
    // Validate all inputs before running even the first inline classic.
    try {
      const requests = [];
      for (const [script, href] of initialUrls) {
        const url = new URL(href);
        if (url.origin !== new URL(baseUrl).origin) requests.push({ script, url });
      }
      if (requests.length !== state._duiRecordedScripts) throw new Error('script-count');
      responses = recordedScripts(artifactReads.get('html:').sha256, requests, readScriptRecord);
    } catch (error) {
      const reason = /^script-[a-z-]+$/.test(error.message) ? error.message : 'script-package-unavailable';
      documentScriptFailures.push({ type: 'external-script-unavailable', source: 'recorded-script', reason });
      return null;
    }
  }
  if (documentScriptsMode) {
    const deferred = entries.filter(entry => entry.kind === 'classic' && entry.scheduling === 'deferred');
    if (entries.some(entry => entry.kind === 'classic' && entry.scheduling === 'async') ||
        deferred.length !== (state._duiDeferredScripts ?? 0) ||
        deferred.some(entry => responses?.has(entry.script) || entry.script.hasAttribute('charset') ||
          entry.script.hasAttribute('attributionsrc'))) {
      documentScriptFailures.push({ type: 'external-script-unavailable', reason: 'script-order-unproven' });
      return null;
    }
  }
  return { entries, initialUrls, responses, overrideEntry: null, skipDocumentModules: false };
}
async function executeDocumentLifecycle(plan) {
  const doc = window.document;
  const ready = Object.getOwnPropertyDescriptor(doc, 'readyState');
  let phase = 'loading';
  Object.defineProperty(doc, 'readyState', { configurable: true, get: () => phase });
  lifecycleEvidence.phases.push('loading');
  const setPhase = (next) => {
    phase = next;
    lifecycleEvidence.phases.push(next);
  };
  const dispatch = (target, targetName, type, event, extra = {}) => {
    lifecycleEvidence.events.push({ type, target: targetName, readyState: phase, ...extra });
    target.dispatchEvent(event);
  };
  const unchanged = (entry) => {
    if (!documentScriptsMode || !entry.script) return true;
    const script = entry.script;
    if (!script.isConnected || script.ownerDocument !== doc ||
        lifecycleScriptSignature(script) !== entry.signature) {
      documentScriptFailures.push({ type: 'external-script-unavailable', reason: 'script-changed' });
      return false;
    }
    return true;
  };
  const executeClassicEntry = async (entry) => {
    if (!unchanged(entry)) return false;
    const script = entry.script;
    if (entry.external) {
      if (!documentScriptsMode && !shellClassicScriptsMode) return true;
      const failuresBefore = documentScriptFailures.length;
      executeExternalClassicScript(script, entry.initialUrl, plan.responses?.get(script),
        entry.scheduling === 'deferred');
      if (documentScriptsMode && documentScriptFailures.length) return false;
      await hostTaskBoundary();
      // A script whose input failed fires error in a browser, never load.
      if (documentScriptFailures.length === failuresBefore) {
        script.dispatchEvent(new window.Event('load'));
        await hostTaskBoundary();
      }
    } else {
      executeInlineScript(script, entry.inlineSource);
      if (documentScriptsMode && documentScriptFailures.length) return false;
    }
    await hostTaskBoundary();
    return true;
  };
  const executeModuleEntry = async (entry) => {
    if (!unchanged(entry)) return false;
    // Mount evidence belongs to the module graph, not the classic prelude.
    observeMount();
    let mod;
    if (entry.inlineSource !== null) {
      mod = instantiateInlineDocumentModule(entry.inlineSource, entry.moduleIndex);
      await linkInlineModule(mod, path.resolve(htmlPath));
    } else {
      mod = instantiateModule(entry.moduleSrc, null, 'entry');
      await linkModule(mod);
    }
    await memoryCheckpoint('module-linked');
    evaluateDocumentModule(mod);
    await memoryCheckpoint('module-evaluated');
    await hostTaskBoundary();
    if (entry.script?.hasAttribute('src')) {
      entry.script.dispatchEvent(new window.Event('load'));
      await hostTaskBoundary();
    }
    return true;
  };
  try {
    for (const entry of plan.entries) {
      if (entry.kind === 'classic' && entry.scheduling === 'parser') {
        if (!await executeClassicEntry(entry)) return;
      }
    }
    setPhase('interactive');
    dispatch(doc, 'document', 'readystatechange', new window.Event('readystatechange'));
    await hostTaskBoundary();
    for (const entry of plan.entries) {
      if (entry.scheduling !== 'deferred') continue;
      if (entry.kind === 'module') {
        if (plan.skipDocumentModules) continue;
        if (!await executeModuleEntry(entry)) return;
      } else if (!await executeClassicEntry(entry)) return;
    }
    if (plan.overrideEntry && !await executeModuleEntry(plan.overrideEntry)) return;
    // Without a module graph the mount boundary still precedes the events.
    observeMount();
    dispatch(doc, 'document', 'DOMContentLoaded', new window.Event('DOMContentLoaded', { bubbles: true }));
    await hostTaskBoundary();
    for (const entry of plan.entries) {
      if (entry.scheduling !== 'async') continue;
      if (entry.kind === 'module') {
        if (plan.skipDocumentModules) continue;
        if (!await executeModuleEntry(entry)) return;
      } else if (!await executeClassicEntry(entry)) return;
    }
    setPhase('complete');
    dispatch(doc, 'document', 'readystatechange', new window.Event('readystatechange'));
    await hostTaskBoundary();
    dispatch(window, 'window', 'load', new window.Event('load'));
    await hostTaskBoundary();
    dispatch(window, 'window', 'pageshow', new window.PageTransitionEvent('pageshow', { persisted: false }),
      { persisted: false });
    await hostTaskBoundary();
  } finally {
    if (ready) Object.defineProperty(doc, 'readyState', ready);
    else delete doc.readyState;
  }
}
function installScriptObserver() {
  const scriptObserver = new window.MutationObserver((records) => {
    const added = [];
    for (const record of records) {
      for (const node of record.addedNodes) {
        if (node?.nodeType !== 1) continue;
        if (node.localName === 'script') added.push(node);
        if (node.querySelectorAll) added.push(...node.querySelectorAll('script'));
      }
    }
    for (const script of added) {
      if (script.src) {
        if (shellClassicScriptsMode) executeExternalClassicScript(script);
        else network.pending.push({ url: script.src, type: 'script' });
      } else executeInlineScript(script);
    }
  });
  scriptObserver.observe(window.document, { childList: true, subtree: true });
}
installScriptObserver();
function installWindowErrorHandlers() {
  window.addEventListener('error', (event) => {
    event.preventDefault();
    recordUncaughtError('error', event.error ?? event.message);
  });
  window.addEventListener('unhandledrejection', (event) => {
    event.preventDefault();
    recordUncaughtError('unhandledrejection', event.reason);
  });
}
installWindowErrorHandlers();

// A text annotation may extend an existing caption. Preserve references to
// the original children, not markup or an application-supplied identifier.
const annotationHosts = new Set(['label', 'legend', 'caption', 'figcaption', 'dt', 'th', 'p',
  'h1', 'h2', 'h3', 'h4', 'h5', 'h6']);
const annotationTags = new Set(['span', 'small', 'strong', 'em', 'mark', 'sup', 'sub']);
const annotationContent = new WeakMap();
// Bind a generated decorative vector to the exact slot of a removed
// empty inline placeholder. Never transfer the placeholder's identity.
const iconSlots = new WeakMap();
const iconSiblings = new WeakMap();
const vectorWitnesses = new WeakMap();
const vectorNamespace = 'http://www.w3.org/2000/svg';
function emptyIconSlot(node) {
  return node instanceof window.HTMLElement && ['i', 'span'].includes(node.localName) &&
    !node.firstChild && !hasShadowTree(node) && node.attributes.length === 1 &&
    !!node.getAttribute('class')?.trim() && idlUtils.implForWrapper(node)?._isValue == null;
}
function newVectorNode(node, name) {
  return node?.namespaceURI === vectorNamespace && node.localName === name &&
    node.ownerDocument === window.document && !shippedPaths.has(node) &&
    elementProvenance.get(node)?.mechanism === 'createElementNS' && !hasShadowTree(node);
}
function vectorAtSlot(slot) {
  const { parent, old, before } = slot;
  if (old.parentNode || !emptyIconSlot(old) || !parent.isConnected || hasShadowTree(parent) ||
      parent.childNodes.length > 256) return;
  let i = 0, svg;
  for (const node of parent.childNodes) {
    if (node.nodeType === 8) continue;
    const pair = before[i++];
    if (!pair) return;
    if (pair[0] === old) svg = node;
    else if (pair[0] !== node || pair[1] !== node.nodeValue) return;
  }
  if (i !== before.length || !newVectorNode(svg, 'svg') || svg.childNodes.length !== 1 ||
      !newVectorNode(svg.firstChild, 'path') || svg.firstChild.firstChild) return;
  return svg;
}
function witnessVectors(records) {
  const added = new Set();
  for (const r of records) for (const node of r.addedNodes) {
    if (newVectorNode(node, 'svg') && !generatedInsertions.has(node) && node.parentElement === r.target)
      added.add(node);
  }
  if (!added.size) return;
  for (const r of records) for (const node of r.removedNodes) {
    const slot = iconSlots.get(node);
    if (!slot || r.target !== slot.parent) continue;
    const svg = vectorAtSlot(slot);
    if (!svg || !added.delete(svg)) continue;
    const witness = { slot, svg, path: svg.firstChild };
    vectorWitnesses.set(svg, witness);
    vectorWitnesses.set(svg.firstChild, witness);
  }
}
function vectorReplacement(node) {
  const w = vectorWitnesses.get(node);
  if (!w || vectorAtSlot(w.slot) !== w.svg || w.svg.firstChild !== w.path) return;
  return shippedPaths.get(w.slot.old);
}
const initialContentEmpty = new WeakMap();
function indexInitialContent() {
  for (const element of window.document.querySelectorAll('*')) {
    if (documentScriptsMode && emptyIconSlot(element)) {
      const parent = element.parentElement;
      if (parent instanceof window.HTMLElement && shippedPaths.get(parent)?.startsWith('/html[1]/body[1]/') &&
          parent.childNodes.length <= 256 && !parent.hasAttribute('is') && !hasShadowTree(parent) &&
          idlUtils.implForWrapper(parent)?._isValue == null) {
        let before = iconSiblings.get(parent);
        if (!before) {
          before = [...parent.childNodes].filter(n => n.nodeType !== 8).map(n => [n, n.nodeValue]);
          iconSiblings.set(parent, before);
        }
        iconSlots.set(element, { parent, old: element, before });
      }
    }
    if (documentScriptsMode && annotationHosts.has(element.localName) &&
        [...element.childNodes].some(n => n.nodeType === 3 && n.data.trim())) {
      annotationContent.set(element, [...element.childNodes].map(node => [node, node.nodeValue]));
    }
    initialContentEmpty.set(element, element.children.length === 0 && (element.textContent ?? '').trim() === '');
  }
}
indexInitialContent();
// Preserve ownership of parsed markup without assigning the container's
// source location to its children. The native setter runs exactly once.
// Only an initially empty, still empty shipped container can qualify.
const parsedDocumentNodes = new WeakMap();
function documentContainer(node) {
  const path = shippedPaths.get(node);
  return path?.startsWith('/html[1]/body[1]/') && node.ownerDocument === window.document &&
    node instanceof window.HTMLElement && !hasShadowTree(node) &&
    ['main', 'div', 'span', 'section', 'article', 'aside', 'header', 'footer', 'output'].includes(node.localName) &&
    !node.hasAttribute('is') && idlUtils.implForWrapper(node)?._isValue == null;
}
function installParsedMarkupOwnership() {
  if (documentScriptsMode) {
    const proto = window.Element.prototype;
    const descriptor = Object.getOwnPropertyDescriptor(proto, 'innerHTML');
    if (descriptor?.configurable && descriptor.set) {
      Object.defineProperty(proto, 'innerHTML', {
        ...descriptor,
        set(value) {
          const eligible = initialContentEmpty.get(this) && documentContainer(this) &&
            this.isConnected && !this.firstChild && typeof value === 'string';
          descriptor.set.call(this, value);
          if (!eligible) return;
          // Record actual references and their direct owners. Never transfer
          // proof to clones, nodes adopted from another tree or later moves.
          const pending = [this];
          while (pending.length) {
            const parent = pending.pop();
            for (const child of parent.children) {
              if (shippedPaths.has(child) || elementProvenance.has(child)) continue;
              parsedDocumentNodes.set(child, { parent, owner: this });
              pending.push(child);
            }
          }
        },
      });
    }
  }
}
installParsedMarkupOwnership();
function annotationOwner(element) {
  const parent = element.parentElement;
  const original = annotationContent.get(parent);
  if (!original || !annotationTags.has(element.localName) || !element.isConnected ||
      !(element instanceof window.HTMLElement) || !directlyCreatedElement(element) ||
      !(parent instanceof window.HTMLElement) || parent.hasAttribute('is') ||
      idlUtils.implForWrapper(parent)?._isValue != null || hasShadowTree(parent) ||
      element.childNodes.length !== 1 || element.firstChild.nodeType !== 3 ||
      !element.firstChild.data.trim() || parent.lastChild !== element ||
      parent.childNodes.length !== original.length + 1) return undefined;
  // Only the trailing element can be a candidate, so this prefix check is
  // linear across all owners, even under a very large sibling list.
  let current = parent.firstChild;
  for (const [node, value] of original) {
    if (current !== node || node.nodeValue !== value) return undefined;
    current = current.nextSibling;
  }
  const owner = shippedPaths.get(parent);
  return current === element && owner?.startsWith('/html[1]/body[1]/') ? owner : undefined;
}
const runtimeAdditiveTags = new Set([
  'a', 'abbr', 'article', 'aside', 'b', 'bdi', 'bdo', 'blockquote', 'br', 'button',
  'cite', 'code', 'data', 'dd', 'del', 'dfn', 'div', 'dl', 'dt', 'em', 'figcaption',
  'figure', 'footer', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6', 'header', 'hr', 'i', 'ins',
  'kbd', 'li', 'main', 'mark', 'nav', 'ol', 'output', 'p', 'pre', 'q', 'rp', 'rt',
  'ruby', 's', 'samp', 'section', 'small', 'span', 'strong', 'sub', 'sup', 'time',
  'u', 'ul', 'var', 'wbr',
]);
function nearestRuntimeOwner(element) {
  let current = element.parentElement;
  while (current) {
    const owner = shippedPaths.get(current);
    if (owner) return owner;
    current = current.parentElement;
  }
  return undefined;
}
function runtimeBodyOwner(owner) {
  return owner === '/html[1]/body[1]' || owner?.startsWith('/html[1]/body[1]/');
}
function runtimeAdditiveAttributes(element) {
  for (const attribute of element.attributes) {
    const name = attribute.name;
    if (name === 'class' || name === 'id' || name === 'style' || name.startsWith('aria-') ||
        (name === 'href' && element.localName === 'a') ||
        (name === 'type' && element.localName === 'button' && attribute.value.toLowerCase() === 'button')) continue;
    return false;
  }
  return true;
}
function sameDocumentFragmentAnchor(element) {
  const fragment = element.getAttribute('href');
  if (!fragment?.startsWith('#') || fragment.length === 1) return false;
  try {
    return new URL(fragment, element.baseURI).href.split('#')[0] === window.location.href.split('#')[0];
  } catch { return false; }
}
function runtimeInteractiveTag(element) {
  return element.localName === 'a' || element.localName === 'button';
}
function generatedInteractiveAncestor(element) {
  let current = element.parentElement;
  while (current && !shippedPaths.has(current)) {
    if (runtimeInteractiveTag(current)) return true;
    current = current.parentElement;
  }
  return false;
}
function directText(element) {
  return [...element.childNodes].some((node) => node.nodeType === 3 && node.data.trim());
}
function runtimeAdditiveElement(element) {
  if (!directlyCreatedElement(element) || !(element instanceof window.HTMLElement) ||
      !runtimeAdditiveTags.has(element.localName) || !runtimeAdditiveAttributes(element)) return false;
  if (element.localName === 'a' && !sameDocumentFragmentAnchor(element)) return false;
  if (directText(element) && !runtimeInteractiveTag(element) && !generatedInteractiveAncestor(element)) return false;
  if (!runtimeInteractiveTag(element)) return true;
  for (const descendant of element.querySelectorAll('*')) {
    if (shippedPaths.has(descendant)) return false;
  }
  for (let current = element.parentElement; current; current = current.parentElement) {
    if (['a', 'button', 'label'].includes(current.localName)) return false;
  }
  return true;
}
function runtimeDocumentOwner(element) {
  if (shippedPaths.has(element)) return undefined;
  const annotation = annotationOwner(element);
  if (annotation) return { mechanism: 'createElement', owner: annotation, annotation: true };
  const parsed = parsedDocumentNodes.get(element);
  if (parsed) {
    if (parsed.parent !== element.parentElement || !element.isConnected ||
        element.ownerDocument !== window.document || !(element instanceof window.HTMLElement) ||
        hasShadowTree(element) || idlUtils.implForWrapper(element)?._isValue != null ||
        !documentContainer(parsed.owner)) return undefined;
    return { mechanism: 'innerHTML', owner: shippedPaths.get(parsed.owner) };
  }
  if (!runtimeAdditiveElement(element)) return undefined;
  const owner = nearestRuntimeOwner(element);
  return runtimeBodyOwner(owner) ? { mechanism: 'createElement', owner } : undefined;
}
function documentElementProvenance(node) {
  if (documentScriptsMode && !shippedPaths.has(node)) {
    const replaced = vectorReplacement(node);
    if (replaced) return { label: 'runtime-created', confidence: 'low', runtimeOnly: true,
      mechanism: 'createElementNS', replaced };
    const specific = runtimeOnlyLeaf(node) || runtimeResourceHint(node) || runtimeAccessibilityNode(node);
    const addition = specific ? undefined : runtimeDocumentOwner(node);
    if (addition || specific) {
      return { label: 'runtime-created', confidence: 'low', runtimeOnly: true,
        mechanism: addition?.mechanism ?? 'createElement', runtimeOwner: addition?.owner,
        runtimeAnnotation: addition?.annotation };
    }
  }
  return provenanceFor(node);
}
const NON_MARKUP_BODY_TAGS = new Set(['script', 'style', 'template', 'link', 'meta', 'noscript']);
const initialMeaningfulChildren = new WeakMap();
// A classic prelude to a separate module is not the app entry.
const archivedClassicBoot = Boolean(state.archivedRoute) && !entryOverride &&
  !documentScriptsMode && !window.document.querySelector('script[type="module" i]');
const scriptOnlyContainers = new WeakSet();
const initialMeaningfulChildSet = new WeakSet();
function indexInitialChildren() {
  for (const element of window.document.querySelectorAll('*')) {
    const children = [...element.childNodes].filter(
      (child) =>
        (child.nodeType === 1 && !NON_MARKUP_BODY_TAGS.has(child.localName))
        || (child.nodeType === 3 && (child.textContent ?? '').trim() !== ''),
    );
    initialMeaningfulChildren.set(element, children);
    if (archivedClassicBoot && !children.length && element.children.length &&
        [...element.children].every(child => child.localName === 'script' &&
          executableDataScript(child) && inlineScriptData(child))) {
      scriptOnlyContainers.add(element);
    }
    for (const child of children) initialMeaningfulChildSet.add(child);
  }
}
indexInitialChildren();
const removedInitialMeaningfulChildren = new WeakSet();
function bodyElementCount() {
  return window.document.body?.querySelectorAll('*').length ?? 0;
}
function meaningfulBodyElementCount() {
  if (!window.document.body) return 0;
  return [...window.document.body.querySelectorAll('*')].filter(
    (element) => !NON_MARKUP_BODY_TAGS.has(element.localName),
  ).length;
}
function collectInitialShellMarkupNodes() {
  if (!window.document.body) return [];
  const nodes = [];
  for (const child of window.document.body.childNodes) {
    if (child.nodeType === 3) {
      if ((child.textContent ?? '').trim() !== '') nodes.push(child);
      continue;
    }
    if (child.nodeType !== 1 || NON_MARKUP_BODY_TAGS.has(child.localName)) continue;
    for (const contentNode of child.childNodes) {
      if (contentNode.nodeType === 1 && !NON_MARKUP_BODY_TAGS.has(contentNode.localName)) {
        nodes.push(contentNode);
      } else if (contentNode.nodeType === 3 && (contentNode.textContent ?? '').trim() !== '') {
        nodes.push(contentNode);
      }
    }
  }
  return nodes;
}
function executableDataScript(script) {
  return !script.src && executableClassicScript(script);
}
function inlineScriptData(script) {
  return !script.src && (script.textContent ?? '').trim() !== '';
}
// The original main content must survive in place. A replaced shell, a
// heading-only stub, or a change of body text cannot resolve router ambiguity.
function documentContent() {
  const mains = window.document.querySelectorAll('main');
  if (mains.length !== 1) return null;
  const main = mains[0];
  const headings = main.querySelectorAll('h1');
  if (!headings.length) return null;
  // A card may have its own heading. Bind every such heading to its
  // original article instead of picking the first heading in the tree.
  const articles = [];
  let heading = null;
  let headingIndex = 0;
  for (const node of headings) {
    const title = node.textContent;
    if (!title.trim() || node.closest('[hidden],[aria-hidden="true" i],[inert]')) return null;
    const article = node.closest('article');
    if (headings.length > 1 && article && main.contains(article)) {
      articles.push({ node, article, title });
    } else {
      if (heading) return null;
      headingIndex = articles.length;
      heading = node;
    }
  }
  if (!heading) return null;
  const text = main.textContent.trim();
  if (text === heading.textContent.trim()) return null;
  return { main, heading, headingIndex, text, title: heading.textContent, articles };
}
function retainsHeadings(original, current) {
  return Boolean(current && original.heading === current.heading &&
    original.headingIndex === current.headingIndex && original.articles.length === current.articles.length &&
    original.articles.every(({ node, article, title }, i) => {
      const actual = current.articles[i];
      return actual.node === node && actual.article === article && actual.title === title;
    }));
}
const originalContent = mappedPath ? documentContent() : null;
// Static pages can have several headings or none. Pin the shipped body
// itself and its contents, independently of the module hydration proof.
const mountedBody = mappedPath && sitePrefix && documentScriptsMode ? window.document.body : null;
// Compare original object identities, document order, text and visibility
// flags on those original nodes. Generated additive nodes are ignored here
// and proved separately; a wrapper may therefore enclose shipped markup
// without changing its order.
// Attribute changes remain subject to the host's static mutation and style checks.
function mountedBodyNodes(body) {
  const walker = window.document.createTreeWalker(body, 5 /* elements and text */);
  const nodes = [];
  for (let node = body; node; node = walker.nextNode()) {
    nodes.push({ node, text: node.nodeValue,
      hidden: node.nodeType === 1 && (node.hidden || node.hasAttribute('inert') || node.getAttribute('aria-hidden') === 'true') });
  }
  return nodes;
}
const mountedNodes = mountedBody ? mountedBodyNodes(mountedBody) : null;
function retainsMountedBody() {
  if (!mountedBody || mountedBody !== window.document.body || mountedNodes.length < 2) return false;
  const original = new Set(mountedNodes.map(({ node }) => node));
  let index = 0;
  for (const { node, text, hidden } of mountedBodyNodes(mountedBody)) {
    if (!original.has(node)) continue;
    const initial = mountedNodes[index++];
    if (!initial || node !== initial.node || text !== initial.text || hidden !== initial.hidden) return false;
  }
  return index === mountedNodes.length;
}
const initialBodyElements = bodyElementCount();
const initialMeaningfulBodyElements = meaningfulBodyElementCount();
const initialShellMarkupNodes = collectInitialShellMarkupNodes();
const initialShellMarkupNodeSet = new Set(initialShellMarkupNodes);
const removedInitialShellMarkupNodes = new Set();
const shellHasInitialMarkup = initialShellMarkupNodes.length > 0;
const shellExecutableInlineScripts = [...window.document.querySelectorAll('script')].filter(executableDataScript).length;
const shellInlineScriptData = [...window.document.querySelectorAll('script')].filter(inlineScriptData).length;
const shellModuleScripts = window.document.querySelectorAll('script[type="module"][src]').length;
const addedBodyElements = [];
let addedBodyElementCount = 0;
let bodyCharacterDataMutations = 0;
const documentScriptMutations = {
  addedElementCount: 0,
  reinsertedElementCount: 0,
  childListMutationCount: 0,
  unprovenMutationCount: 0,
  removedElementCount: 0,
  attributeMutationCount: 0,
  characterDataMutationCount: 0,
  nonShellMutationCount: 0,
  reinsertedGeneratedElementCount: 0,
};
function mutationTargetIsShell(target) {
  const element = target?.nodeType === 1 ? target : target?.parentElement;
  return element ? shellElements.has(element) : false;
}
function countElements(node) {
  if (node?.nodeType !== 1) return 0;
  return 1 + node.querySelectorAll('*').length;
}
// Mutation addition records name only their roots. Account descendants by
// object identity; only a reference held since parsing can prove that the
// inserted element came from the shell.
const generatedInsertions = new WeakSet();
let distinctGeneratedCount = 0;
const liveAdditions = new WeakSet();
let witnessedAdditions = 0;
const initialShippedElements = [...window.document.querySelectorAll('*')];
// The public shadowRoot accessor hides closed roots. Neither mode is in
// the light DOM serialized below, so neither can be counted as an empty box.
function hasShadowTree(element) {
  return !!idlUtils.implForWrapper(element)?._shadowRoot;
}
function documentMutationEvidence() {
  if (!documentScriptsMode) return undefined;
  let connectedGeneratedCount = 0;
  let runtimeOnlyLeafCount = 0;
  let runtimeResourceHintCount = 0;
  let runtimeAccessibilityCount = 0;
  let runtimeIconCount = 0;
  let runtimeContainerCount = 0;
  let shadowHostCount = 0;
  let survivingAdditions = 0;
  for (const element of window.document.querySelectorAll('*')) {
    if (hasShadowTree(element)) shadowHostCount += 1;
    if (!generatedInsertions.has(element)) continue;
    connectedGeneratedCount += 1;
    if (vectorReplacement(element)) {
      if (element.localName === 'svg') runtimeIconCount += 1;
    } else if (runtimeOnlyLeaf(element)) runtimeOnlyLeafCount += 1;
    else if (runtimeResourceHint(element)) runtimeResourceHintCount += 1;
    else if (runtimeAccessibilityNode(element)) runtimeAccessibilityCount += 1;
    else if (runtimeDocumentOwner(element)) runtimeContainerCount += 1;
    else continue;
    if (liveAdditions.has(element)) survivingAdditions += 1;
  }
  return {
    ...documentScriptMutations,
    shadowHostCount,
    unprovenMutationCount: documentScriptMutations.unprovenMutationCount + witnessedAdditions - survivingAdditions,
    detachedShippedElementCount: initialShippedElements.filter((element) => !element.isConnected).length,
    connectedGeneratedCount,
    runtimeOnlyLeafCount,
    runtimeResourceHintCount,
    runtimeAccessibilityCount,
    runtimeContainerCount,
    runtimeIconCount,
    detachedGeneratedCount: distinctGeneratedCount - connectedGeneratedCount,
  };
}
// A detached, passive layout probe must already be gone when the observer
// sees the insertion. A node surviving even one checkpoint cannot qualify
// later merely by disappearing. Live generated CSS is verified by the host.
// Ownership, not invisibility. Keep the actual box and styles in the tree.
// The host independently checks the selected snapshot and all dependencies.
// A head link whose rel tokens are all resource hints draws nothing and adds no style
// sheet. It only asks the user agent to fetch or connect ahead of use (#1488).
const RESOURCE_HINT_RELS = new Set(['dns-prefetch', 'modulepreload', 'preconnect', 'prefetch', 'preload']);
const RESOURCE_HINT_ATTRIBUTES = new Set(['as', 'crossorigin', 'fetchpriority', 'href', 'rel', 'type']);
function resourceHintLink(element) {
  const names = Array.from(element.attributes, (attribute) => attribute.name);
  if (!names.includes('rel') || !names.includes('href') ||
      names.some((name) => !RESOURCE_HINT_ATTRIBUTES.has(name))) return false;
  const tokens = element.getAttribute('rel').replace(/[A-Z]/g, (letter) => letter.toLowerCase())
    .split(/[\t\n\f\r ]+/).filter(Boolean);
  return tokens.length > 0 && tokens.every((token) => RESOURCE_HINT_RELS.has(token));
}
function createdLeaf(element) {
  return elementProvenance.get(element)?.mechanism === 'createElement' &&
    element.ownerDocument === window.document && !element.childNodes.length &&
    !hasShadowTree(element) && !shippedPaths.has(element);
}
// Counted apart from runtime-only leaves: the element is never rendered, so it
// cannot leave the drawn screen unverified. Its requests stay in the network ledger.
function runtimeResourceHint(element) {
  return createdLeaf(element) && element instanceof window.HTMLLinkElement &&
    shippedPaths.get(element.parentElement) === '/html[1]/head[1]' && resourceHintLink(element);
}
function runtimeOnlyLeaf(element) {
  if (!createdLeaf(element)) return false;
  const owner = shippedPaths.get(element.parentElement);
  if (owner === '/html[1]/head[1]' && element instanceof window.HTMLMetaElement) {
    return element.attributes.length === 2 && element.hasAttribute('content') &&
      ['theme-color', 'color-scheme'].includes(element.getAttribute('name'));
  }
  return owner === '/html[1]/body[1]' &&
    (element instanceof window.HTMLDivElement || element instanceof window.HTMLSpanElement) &&
    element.attributes.length === 1 && !!element.getAttribute('style')?.trim();
}
// The worker witnesses identity and effective link destinations. The host
// independently checks the shape and attributes of the whole selected group.
function runtimeAccessibilityNode(element) {
  if (!element.isConnected || !directlyCreatedElement(element)) return false;
  if (element instanceof window.HTMLAnchorElement) {
    const fragment = element.getAttribute('href');
    if (!fragment?.startsWith('#') || fragment.length === 1 ||
        !element.parentElement || !directlyCreatedElement(element.parentElement) ||
        shippedPaths.get(element.parentElement.parentElement) !== '/html[1]/body[1]') return false;
    try {
      return new URL(fragment, element.baseURI).href.split('#')[0] === window.location.href.split('#')[0];
    } catch { return false; }
  }
  if (shippedPaths.get(element.parentElement) !== '/html[1]/body[1]') return false;
  if (element instanceof window.HTMLDivElement && element.getAttribute('role') === 'status') {
    return !element.firstChild;
  }
  return (element instanceof window.HTMLDivElement || element.localName === 'nav') &&
    element.firstElementChild instanceof window.HTMLAnchorElement;
}
// Selector feature tests may temporarily attach a form grouping element.
// Unlike a plain box, a fieldset can own controls. Only an already-detached
// root and empty, directly created probe boxes can qualify. Do not infer
// safety from a missing final node, an id pattern, or a library name.
function detachedSelectorProbe(element, mutation) {
  if (element.isConnected || element.parentNode !== null ||
      !directlyCreatedElement(element) ||
      (element.attributes.length && (element.attributes.length !== 1 || !element.hasAttribute('id')))) return false;
  if (mutation && (mutation.removedNodes.length ||
      (mutation.type === 'attributes' && mutation.attributeName !== 'id'))) return false;
  // Bound inspection per record even when the entire batch targets one node.
  const child = element.firstChild;
  return !child || (!child.nextSibling &&
    (child instanceof window.HTMLDivElement || child instanceof window.HTMLSpanElement) &&
    directlyCreatedElement(child) && !child.attributes.length && !child.firstChild);
}
function directlyCreatedElement(element) {
  return elementProvenance.get(element)?.mechanism === 'createElement' &&
    element.ownerDocument === window.document && !shippedPaths.has(element) &&
    !hasShadowTree(element) && idlUtils.implForWrapper(element)?._isValue == null;
}
function accountedHelper(element, mutation) {
  if (element instanceof window.HTMLFieldSetElement) return detachedSelectorProbe(element, mutation);
  if (mutation && element.parentElement instanceof window.HTMLFieldSetElement &&
      !shippedPaths.has(element.parentElement)) return false;
  if (vectorReplacement(element) || runtimeOnlyLeaf(element) || runtimeResourceHint(element) ||
      runtimeAccessibilityNode(element) || runtimeDocumentOwner(element)) {
    if (!liveAdditions.has(element)) {
      liveAdditions.add(element);
      witnessedAdditions += 1;
    }
    return true;
  }
  if (element instanceof window.HTMLStyleElement) {
    return element.parentElement === window.document.head;
  }
  return !element.isConnected &&
    (element instanceof window.HTMLDivElement || element instanceof window.HTMLSpanElement) &&
    !element.hasAttribute('is');
}
function recordDocumentInsertion(element, recordRoot = false) {
  if (shippedPaths.has(element)) {
    documentScriptMutations.addedElementCount += 1;
    documentScriptMutations.reinsertedElementCount += 1;
    return;
  }
  const firstInsertion = !generatedInsertions.has(element);
  if (firstInsertion || recordRoot) documentScriptMutations.addedElementCount += 1;
  if (firstInsertion) {
    generatedInsertions.add(element);
    distinctGeneratedCount += 1;
  } else if (recordRoot) {
    documentScriptMutations.reinsertedGeneratedElementCount += 1;
  }
  if (firstInsertion && !accountedHelper(element)) documentScriptMutations.unprovenMutationCount += 1;
}
const concealedInsertions = new WeakSet();
function recordConcealedInsertion(element) {
  if (concealedInsertions.has(element)) return;
  concealedInsertions.add(element);
  documentScriptMutations.unprovenMutationCount += 1;
}
// Mutation records are delivered after a whole script task. A root inserted
// empty can therefore already contain a node whose own later insertion record
// is in the same batch. Do not count that subtree through both records. A
// shipped descendant of a generated root, or a first-seen generated descendant
// of a shipped root, has no such record: it changed inside a detached subtree,
// where the observer cannot prove what else changed.
function recordDocumentInsertionDescendant(element, addedRoots, shippedRoot) {
  if (addedRoots.has(element)) return;
  if (shippedPaths.has(element)) {
    if (!shippedRoot) recordConcealedInsertion(element);
  } else if (shippedRoot && !generatedInsertions.has(element)) {
    recordConcealedInsertion(element);
  }
  recordDocumentInsertion(element);
  for (const child of element.children) {
    recordDocumentInsertionDescendant(child, addedRoots, shippedRoot);
  }
}
function recordDocumentInsertionTree(element, addedRoots) {
  recordDocumentInsertion(element, true);
  const shippedRoot = shippedPaths.has(element);
  for (const child of element.children) {
    recordDocumentInsertionDescendant(child, addedRoots, shippedRoot);
  }
}
const documentMutationObserverOptions = {
  childList: true,
  subtree: true,
  characterData: true,
  attributes: true,
};
let documentScriptObserver;
function installDocumentMutationObserver() {
  documentScriptObserver = documentScriptsMode
    ? new window.MutationObserver((records) => {
        witnessVectors(records);
        const addedRoots = new Set();
        for (const record of records) {
          for (const node of record.addedNodes) {
            if (node.nodeType === 1) addedRoots.add(node);
          }
        }
        for (const record of records) {
          // Shadow-tree mutations are not light-DOM shipped-markup mutations. The
          // shadow boundary evidence is serialized and validated separately, so
          // counting them here would both reject a valid shadow proof and mix two
          // independent mutation scopes.
          if (mutationTargetInObservedShadowTree(record.target)) continue;
          if (!mutationTargetIsShell(record.target)) {
            documentScriptMutations.nonShellMutationCount += 1;
            const target = record.target.nodeType === 1 ? record.target : record.target.parentElement;
            if (!target || !accountedHelper(target, record)) documentScriptMutations.unprovenMutationCount += 1;
          }
          if (record.type === 'attributes') {
            documentScriptMutations.attributeMutationCount += 1;
          } else if (record.type === 'characterData') {
            documentScriptMutations.characterDataMutationCount += 1;
          } else if (record.type === 'childList') {
            documentScriptMutations.childListMutationCount += 1;
            for (const node of record.addedNodes) {
              if (node.nodeType !== 1) continue;
              recordDocumentInsertionTree(node, addedRoots);
            }
            for (const node of record.removedNodes) documentScriptMutations.removedElementCount += countElements(node);
          }
        }
      })
    : null;
  if (documentScriptObserver) {
    documentScriptObserver.observe(window.document.documentElement, documentMutationObserverOptions);
  }
}
installDocumentMutationObserver();
// Mutation observers do not follow a shadow boundary by themselves. Register each
// root when it is created so timer mutations inside the tree carry the same
// time-dependent evidence as light-DOM mutations and static documents cannot
// silently borrow their pre-mutation source evidence.
const observedShadowRoots = new WeakSet();
function observeShadowRootEvidence(root) {
  if (!root || observedShadowRoots.has(root)) return;
  observedShadowRoots.add(root);
  timeObserver.observe(root, timeObserverOptions);
  documentScriptObserver?.observe(root, documentMutationObserverOptions);
}
function mutationTargetInObservedShadowTree(target) {
  if (!target) return false;
  if (observedShadowRoots.has(target)) return true;
  const root = typeof target.getRootNode === 'function' ? target.getRootNode() : null;
  return !!root && observedShadowRoots.has(root);
}
function installShadowRootObservation() {
  const originalAttachShadow = window.Element.prototype.attachShadow;
  if (originalAttachShadow) {
    window.Element.prototype.attachShadow = function attachShadow(init) {
      const root = originalAttachShadow.call(this, init);
      observeShadowRootEvidence(root);
      return root;
    };
    for (const element of window.document.querySelectorAll('*')) {
      const impl = idlUtils.implForWrapper(element)?._shadowRoot;
      if (impl) observeShadowRootEvidence(idlUtils.wrapperForImpl(impl));
    }
  }
}
installShadowRootObservation();
function recordMountMutations(records) {
  for (const record of records) {
    if (record.type === 'characterData') {
      if (window.document.body?.contains(record.target)) bodyCharacterDataMutations += 1;
      continue;
    }
    if (record.type !== 'childList') continue;
    for (const node of record.removedNodes) {
      if (!node) continue;
      if (initialMeaningfulChildSet.has(node)) {
        removedInitialMeaningfulChildren.add(node);
      } else if (node.nodeType === 1 && shellElements.has(node)) {
        for (const descendant of node.querySelectorAll('*')) {
          if (initialMeaningfulChildSet.has(descendant)) removedInitialMeaningfulChildren.add(descendant);
        }
      }
      if (!initialShellMarkupNodes.length) continue;
      if (initialShellMarkupNodeSet.has(node)) {
        removedInitialShellMarkupNodes.add(node);
      } else if (node.nodeType === 1 && shellElements.has(node)) {
        for (const initialNode of initialShellMarkupNodes) {
          if (node.contains(initialNode)) removedInitialShellMarkupNodes.add(initialNode);
        }
      }
    }
    for (const node of record.addedNodes) {
      if (node?.nodeType !== 1 || !window.document.body?.contains(node)) continue;
      addedBodyElementCount += 1;
      if (addedBodyElements.length < 128) {
        const parent = node.parentElement;
        addedBodyElements.push({
          node,
          parent,
          tag: node.localName,
          xpath: xpath(node),
          parentXpath: parent ? xpath(parent) : null,
          parentWasShell: parent ? shellElements.has(parent) : false,
          directInsertion: record.target === parent,
          parentInitiallyEmpty: parent ? initialContentEmpty.get(parent) === true : false,
          provenance: provenanceFor(node),
        });
      }
    }
  }
}
let mountObserver;
function installMountObserver() {
  mountObserver = new window.MutationObserver(recordMountMutations);
}
installMountObserver();
let mountObserving = false;
function observeMount() {
  if (mountObserving) return;
  mountObserving = true;
  mountObserver.observe(window.document.documentElement, { childList: true, subtree: true, characterData: true });
}
function mountEvidence() {
  recordMountMutations(mountObserver.takeRecords());
  const survivingShellMarkupNodeCount = initialShellMarkupNodes.filter(
    (node) => window.document.body?.contains(node),
  ).length;
  const removedShellMarkupNodeCount = removedInitialShellMarkupNodes.size;
  const clientMounted = addedBodyElementCount > 0 || bodyCharacterDataMutations > 0;
  const initialShellMarkupReplaced =
    shellHasInitialMarkup
    && survivingShellMarkupNodeCount === 0
    && removedShellMarkupNodeCount > 0
    && addedBodyElementCount > 0;
  return {
    initialBodyElementCount: initialBodyElements,
    initialMeaningfulBodyElementCount: initialMeaningfulBodyElements,
    finalBodyElementCount: bodyElementCount(),
    shellHasInitialMarkup,
    initialShellMarkupNodeCount: initialShellMarkupNodes.length,
    removedShellMarkupNodeCount,
    survivingShellMarkupNodeCount,
    initialShellMarkupReplaced,
    shellHasServerMarkup: shellHasInitialMarkup && !initialShellMarkupReplaced,
    executableInlineScriptCount: shellExecutableInlineScripts,
    inlineScriptDataCount: shellInlineScriptData,
    moduleScriptCount: shellModuleScripts,
    addedBodyElementCount,
    bodyCharacterDataMutations,
    clientMounted,
    addedElements: addedBodyElements.map((entry) => {
      const { node, parent, directInsertion, ...publicEntry } = entry;
      const scriptOnlyMount = directInsertion && scriptOnlyContainers.has(parent) &&
        node.parentElement === parent && window.document.body?.contains(node) &&
        !NON_MARKUP_BODY_TAGS.has(node.localName) &&
        (node.childElementCount > 0 || (node.textContent ?? '').trim() !== '');
      const initialChildren = parent && shellElements.has(parent)
        ? (initialMeaningfulChildren.get(parent) ?? [])
        : [];
      const parentInitialMarkupReplaced =
        initialChildren.length > 0
        && initialChildren.every(
          (child) => removedInitialMeaningfulChildren.has(child) && !parent.contains(child),
        );
      return {
        ...publicEntry,
        ...(scriptOnlyMount ? { parentInitiallyScriptOnly: true } : {}),
        parentInitialMarkupReplaced,
        presentAtSettle: window.document.documentElement.contains(node),
      };
    }),
  };
}

installMissingAccessorProbes();
installMissingBrowserApiProbes();

// Runs the bootstrap, the document scripts and the module graph. A failure is evidence, not a crash.
async function runDocument(dialog) {
  try {
    // Linked author CSS is part of the document input. jsdom loads it
    // asynchronously through the local resource interceptor; wait for the
    // document load boundary (bounded by the execution watchdog) before running
    // app code so measurement reads cannot race that input.
    if (window.document.readyState !== 'complete') {
      await new Promise((resolve) => {
        window.addEventListener('load', resolve, { once: true });
      });
    }
    await memoryCheckpoint('document-loaded');
    runBootstrap();
    // Document scripts and module graphs share one document lifecycle: parser
    // classics, the document-ordered deferred queue, readiness events, and
    // asynchronous scripts in the order the HTML Standard defines for them.
    // An archived document can start its entire client graph inside a
    // classic script. Its first mount may precede the next task boundary.
    if (archivedClassicBoot) observeMount();
    const lifecyclePlan = documentLifecyclePlan();
    if (lifecyclePlan) {
      if (entryOverride) overrideDocumentEntry(lifecyclePlan);
      await executeDocumentLifecycle(lifecyclePlan);
      dialog?.activate();
    }
    await memoryCheckpoint('document-scripts');
    if (!entryOverride) requireScriptEntry(lifecyclePlan);
  } catch (error) {
    setModuleError(serializeError(error, { type: 'module-error' }));
  }
}
// A bootstrap is explicit input, not a framework special case. Build tools that
// emit hydration data can supply it here without changing the executor.
function runBootstrap() {
  if (!bootstrapPath) return;
  // A bootstrap could replace a deferred request before the queue is bound.
  if (documentScriptsMode && state._duiDeferredScripts) throw new Error('deferred-bootstrap-unproven');
  define('__browserlessState', state);
  window.eval(readArtifact(path.resolve(bootstrapPath), 'utf8', 'bootstrap'));
}
function overrideDocumentEntry(lifecyclePlan) {
  if (assetPrefix) throw moduleLoadError('mounted assets require document-owned scripts');
  lifecyclePlan.overrideEntry = {
    script: null,
    kind: 'module',
    scheduling: 'deferred',
    external: false,
    inlineSource: null,
    moduleSrc: entryOverride,
    moduleIndex: -1,
  };
  lifecyclePlan.skipDocumentModules = true;
}
function requireScriptEntry(lifecyclePlan) {
  const hasModuleEntry = lifecyclePlan?.entries.some((entry) => entry.kind === 'module') ?? false;
  const hasClassicBootScript = lifecyclePlan?.entries.some((entry) => entry.kind === 'classic') ?? false;
  if (!hasModuleEntry && !documentScriptsMode && !hasClassicBootScript &&
      !(shellClassicScriptsMode && documentScriptCounts.external > 0)) {
    throw new Error('no module script entry in HTML');
  }
}
await runDocument(mappedDialog);

// What the settling phases reached. A phase that throws leaves its last completed step here.
function settlingProgress() {
  return {
    timerDrain: { fired: 0, remaining: 0, virtualNow: 0 },
    viewportScrollThrough: { scrolled: false, positions: 0, scrollHeight: 0 },
  };
}
// Applications often split rendering between microtasks and task-queue scheduler
// work. Alternate a host task yield with virtual-timer draining. A continuous
// interval or self-rescheduling timer reaches the explicit recurring-callback bound instead of hanging the process.
async function settleDocument(reached) {
  try {
    await hostTaskBoundary();
    reached.timerDrain = await drainVirtualTimers(512);
    await hostTaskBoundary();
    reached.viewportScrollThrough = await scrollViewportThrough();
    await drainRounds(reached, 2);
  } catch (error) {
    recordUncaughtError('settle-error', error);
  }
}
async function drainRounds(reached, rounds) {
  for (let round = 0; round < rounds; round += 1) {
    await hostTaskBoundary();
    reached.timerDrain = await drainVirtualTimers(512);
    await hostTaskBoundary();
  }
}

const progress = settlingProgress();
await settleDocument(progress);
await memoryCheckpoint('settled');

// A route probe drives the application one action at a time; each action settles before the next.
async function driveRouteProbe(reached) {
  try {
    const probeTarget = probeGlobalName ? window[probeGlobalName] : null;
    const drive = probeTarget?.__duiProbeInternalDrive;
    if (typeof drive === 'function') {
      for (let step = 0; step < 128; step += 1) {
        let action = null;
        try {
          action = drive();
        } catch (error) {
          recordUncaughtError('route-probe-drive-error', error);
          break;
        }
        if (!action) break;
        await drainRounds(reached, 3);
      }
    }
    const finalize = probeTarget?.__duiProbeInternalFinalize;
    if (typeof finalize === 'function') finalize();
  } catch (error) {
    recordUncaughtError('route-probe-finalize-error', error);
  }
}
await driveRouteProbe(progress);
await memoryCheckpoint('probe-complete');

function serializeProbeValue(value, depth = 0, seen = new Set()) {
  if (value === null || typeof value === 'string' || typeof value === 'number' || typeof value === 'boolean') return value;
  if (value === undefined) return { kind: 'undefined' };
  if (typeof value === 'bigint') return { kind: 'bigint', text: value.toString() };
  if (typeof value === 'symbol') return { kind: 'symbol', text: String(value) };
  if (typeof value === 'function') {
    let source = '';
    try { source = Function.prototype.toString.call(value); } catch { source = ''; }
    return { kind: 'function', name: value.name || '', source };
  }
  if (typeof value !== 'object') return { kind: typeof value, text: String(value) };
  if (seen.has(value)) return { kind: 'circular' };
  if (depth > 48) return { kind: 'depth-limit' };
  seen.add(value);
  try {
    if (Array.isArray(value)) {
      return value.slice(0, 512).map((item) => serializeProbeValue(item, depth + 1, seen));
    }
    if (value instanceof Promise) return { kind: 'promise' };
    const out = {};
    for (const key of Object.keys(value).slice(0, 256)) {
      if (key.startsWith('__duiProbeInternal')) continue;
      out[key] = serializeProbeValue(value[key], depth + 1, seen);
    }
    return out;
  } finally {
    seen.delete(value);
  }
}

function artifactJavaScriptFiles() {
  const out = [];
  const scan = (directory, depth) => {
    if (depth > 3 || out.length >= 512) return;
    let entries = [];
    try { entries = readdirSync(directory, { withFileTypes: true }); } catch { return; }
    entries.sort((a, b) => a.name.localeCompare(b.name));
    for (const entry of entries) {
      const file = path.join(directory, entry.name);
      if (entry.isDirectory()) scan(file, depth + 1);
      else if (/\.m?js$/.test(entry.name)) out.push(file);
      if (out.length >= 512) return;
    }
  };
  scan(root, 0);
  return out;
}

let artifactJsCache = null;
function artifactJavaScriptSources() {
  if (artifactJsCache) return artifactJsCache;
  artifactJsCache = [];
  for (const file of artifactJavaScriptFiles()) {
    try {
      const text = readArtifact(file, 'utf8');
      if (text.length <= 8 * 1024 * 1024) artifactJsCache.push({ file, text });
    } catch { /* absent or unreadable files stay unavailable */ }
  }
  return artifactJsCache;
}

function lineColumnAt(text, index) {
  let line = 1;
  let lineStart = 0;
  for (let at = 0; at < index; at += 1) {
    if (text.charCodeAt(at) === 10) {
      line += 1;
      lineStart = at + 1;
    }
  }
  return { line, column: index - lineStart + 1 };
}

function annotateFunctionProbe(value) {
  if (typeof value?.source !== 'string' || !value.source) return;
  const matches = [];
  for (const candidate of artifactJavaScriptSources()) {
    let at = candidate.text.indexOf(value.source);
    while (at >= 0) {
      matches.push({ file: candidate.file, index: at });
      at = candidate.text.indexOf(value.source, at + 1);
      if (matches.length > 8) break;
    }
    if (matches.length > 8) break;
  }
  const unique = [];
  for (const item of matches) {
    if (!unique.some((existing) => existing.file === item.file && existing.index === item.index)) unique.push(item);
  }
  if (unique.length === 1) {
    const [{ file, index }] = unique;
    const position = lineColumnAt(readArtifact(file, 'utf8'), index);
    value.generated = { file, ...position };
    const original = lookupOriginal(file, position.line, position.column);
    if (original) value.original = original;
    value.proof = 'unique-generated-function-source';
  } else {
    value.proof = unique.length === 0 ? 'generated-function-source-not-found' : 'ambiguous-generated-function-source';
  }
  delete value.source;
}

function annotateStackProbe(value) {
  if (typeof value?.stack !== 'string') return;
  const frames = [];
  for (const line of value.stack.split('\n')) {
    const match = /(file:\/\/[^\s)]+):(\d+):(\d+)/.exec(line);
    if (!match) continue;
    let file;
    try { file = fileURLToPath(match[1]); } catch { continue; }
    if (!insideRoot(file)) continue;
    const generated = { file, line: Number(match[2]), column: Number(match[3]) };
    const original = lookupOriginal(file, generated.line, generated.column);
    frames.push({ generated, ...(original ? { original } : {}) });
    if (frames.length >= 8) break;
  }
  if (frames.length) value.frames = frames;
  delete value.stack;
}

function annotateProbe(value, seen = new Set()) {
  if (!value || typeof value !== 'object' || seen.has(value)) return;
  seen.add(value);
  if (typeof value.source === 'string') annotateFunctionProbe(value);
  annotateStackProbe(value);
  if (Array.isArray(value)) {
    for (const item of value) annotateProbe(item, seen);
  } else {
    for (const key of Object.keys(value)) annotateProbe(value[key], seen);
  }
  seen.delete(value);
}

function probeOutput() {
  if (!probeGlobalName) return undefined;
  try {
    const raw = window[probeGlobalName];
    const serialized = serializeProbeValue(raw);
    annotateProbe(serialized);
    return serialized;
  } catch (error) {
    return { error: error instanceof Error ? error.message : String(error) };
  }
}

// A queued task proves a deadline exists, not that we observed its result.
// A zero-delay continuation can also leave an already captured deadline
// unfinished. Retain earlier completed states and the independent horizon bit.
function earliestUnfinishedStateTime() {
  let incompleteFrom = Infinity;
  for (const timer of virtualTimers.values()) {
    incompleteFrom = Math.min(incompleteFrom, timer.stateTime);
    if (settleTime !== null && timer.stateTime - settleTime > TIME_STATE_HORIZON_MS) {
      markTimeStateBeyondHorizon();
    }
  }
  return incompleteFrom;
}
function offerTimeStates(incompleteFrom) {
  const sorted = [...postSettleStateTimes]
    .filter(time => time < incompleteFrom)
    .sort((a, b) => a - b);
  const times = sorted.slice(0, TIME_STATE_MAX_COUNT - 1);
  return { times, capped: sorted.length > times.length, options: timeStateOptions(times) };
}
function timeStateOptions(offeredTimes) {
  if (settleTime === null) return [];
  return [
    {
      id: 'settle',
      kind: 'settle',
      timeMs: settleTime,
      afterSettleMs: 0,
      quietMs: SETTLE_QUIET_MS,
      provenance: 'time:settle',
    },
    ...offeredTimes.map((timeMs) => ({
      id: executionTimeStateId('time', timeMs),
      kind: 'time',
      timeMs,
      afterSettleMs: timeMs - settleTime,
      provenance: executionTimeProvenance('time', timeMs),
    })),
  ];
}
function timeStateSelectionError(offeredTimes) {
  if (requestedSettleState) {
    if (settleTime === null) return 'screen-never-settled';
    return selectedTimeSnapshot ? null : 'settled-state-not-captured';
  }
  if (requestedTimeMs === null) return null;
  if (settleTime === null) return 'screen-never-settled';
  if (requestedTimeMs < settleTime) return 'time-before-settle';
  if (requestedTimeMs > settleTime) {
    if (requestedTimeMs - settleTime > TIME_STATE_HORIZON_MS) return 'beyond-virtual-horizon';
    if (!offeredTimes.includes(requestedTimeMs)) return 'not-an-offered-due-time';
  }
  return selectedTimeSnapshot ? null : 'time-state-not-captured';
}
function timeStateReport(snapshot, offered, selectionError, incompleteFrom) {
  // Work left inside the horizon was due before the bounded drain stopped. The
  // combined document may lack its effects, and those values carry no
  // time-dependent mark. Work only past the horizon is the explicit horizon limit.
  const unfinishedFromMs = settleTime !== null && Number.isFinite(incompleteFrom) &&
    incompleteFrom - settleTime <= TIME_STATE_HORIZON_MS
    ? incompleteFrom
    : null;
  return {
    selection: snapshot
      ? {
          id: snapshot.id,
          kind: snapshot.kind,
          timeMs: snapshot.timeMs,
          afterSettleMs: snapshot.afterSettleMs,
          quietMs: snapshot.quietMs,
          provenance: snapshot.provenance,
        }
      : null,
    selectionError,
    bounds: { maxStates: TIME_STATE_MAX_COUNT, horizonMs: TIME_STATE_HORIZON_MS },
    offered: offered.options,
    capped: offered.capped,
    beyondHorizon: timeStateBeyondHorizon,
    unfinishedFromMs,
    unknown: offered.capped || timeStateBeyondHorizon
      ? 'time-states-beyond-the-count-or-horizon-bound-are-unknown'
      : unfinishedFromMs !== null ? 'unfinished-timer-deadlines-are-unknown' : undefined,
  };
}

function inputReport() {
  return {
    html: path.resolve(htmlPath), root, projectRoot, baseUrl,
    ...(assetPrefix ? { assetPrefix } : {}), ...(sitePrefix ? { sitePrefix } : {}),
    isSecureContext: secureContext, width, height, fixedNow, seed,
    ...(state.virtualClock === true ? { virtualClock: true } : {}),
    ...(state.canvasFrame === true ? { canvasFrame: true } : {}),
    measurementRound: layoutMeasurements.round,
  };
}
function determinismReport() {
  return {
    schemaVersion: determinismSchemaVersion,
    fixedNow,
    seed: seed >>> 0,
    locale:
      (typeof state.environment?.language === 'string' && state.environment.language.trim())
        ? state.environment.language.trim()
        : (Intl.DateTimeFormat().resolvedOptions().locale || defaultLocale),
    timezone: Intl.DateTimeFormat().resolvedOptions().timeZone || defaultTimezone,
    clockReads,
    randomReads,
  };
}
// The document as the selected time state recorded it, or as it is now.
function documentReport(snapshot, final) {
  return {
    elementCount: snapshot?.elementCount ?? countDocumentElements(),
    stylesheets: snapshot?.stylesheets ?? final.stylesheets,
    images: snapshot?.images ?? final.media.images,
    canvases: snapshot?.canvases ?? final.canvases,
    tree: snapshot?.tree ?? final.tree,
    html: snapshot?.html ?? window.document.documentElement.outerHTML,
    settledUrl: snapshot?.settledUrl ?? (window.location?.href ?? baseUrl),
    location: snapshot?.location ?? {
      href: window.location.href,
      pathname: window.location.pathname,
      search: window.location.search,
      hash: window.location?.hash ?? '',
    },
  };
}
// Bind each read to its own node in the selected snapshot. Read order and box
// lookup order differ (for example, deterministic text reads need no box).
function bindReadsToNodes(reads, lookups) {
  return reads.map(({ lookupIndex, ...read }) => {
    const lookup = lookups[lookupIndex];
    if ((read.status === 'unknown' || read.readTime) && lookup && lookup.xpath === read.xpath && lookup.settledXpath !== read.xpath) {
      read.settledXpath = lookup.settledXpath;
    }
    return read;
  });
}
function measurementReport(snapshot, lookups, reads) {
  return {
    round: layoutMeasurements.round,
    count: snapshot?.measurementReadCount ?? measurementReadCount,
    truncated: snapshot?.measurementReadsTruncated ?? measurementReadsTruncated,
    reads,
    viewportScrollReads: snapshot?.viewportScrollReads ?? viewportScrollReads,
    intersections: snapshot ? snapshot.intersections : intersectionEvidence(),
    lookupCount: snapshot?.boxLookupCount ?? boxLookupCount,
    lookups,
    unresolvedScrolls: snapshot?.unresolvedScrolls ?? unresolvedScrolls,
    elementScrollMoved: snapshot?.elementScrollMoved ?? hasElementScroll,
    pendingResizes: snapshot?.pendingResizes ?? pendingResizes,
    deliverySnapshot: snapshot ? snapshot.deliverySnapshot : deliverySnapshot,
    nonFiniteDimensions: snapshot ? snapshot.dimensionWrites : dimensionWriteEvidence(),
    nonFiniteAnswers: snapshot?.nonFiniteAnswers ?? nonFiniteLayoutAnswers,
    rectangleMisses: layoutMeasurements.followRectangleReads
      ? (snapshot?.rectangleMisses ?? rectangleMisses) : undefined,
  };
}
// A line breaker can measure a separator only after obtaining word
// widths. Shape both runs independently in the same live font batch.
// Keep observed strings first. Schedule shared separators before speculative
// word runs so a long list of phrases cannot crowd out every word gap.
function textProbeReport() {
  if (!repeatedProbePaths.size) return undefined;
  if (probeTexts.size) {
    for (const run of [' ', '\u00a0', ...probeWords]) {
      if (probeTexts.size >= 256) break;
      probeTexts.add(run);
    }
  }
  return { paths: [...repeatedProbePaths], texts: [...probeTexts] };
}
function failureReport(fatalError, elementCount) {
  if (!fatalError) return null;
  return {
    code: moduleError ? 'execution-module-error' : 'execution-runtime-error',
    error: fatalError,
    missingBrowserApis,
    partialElementCount: elementCount,
  };
}
function shellScriptReport() {
  if (!shellClassicScriptsMode) return undefined;
  return {
    ordering: 'document-order',
    externalExecuted: documentScriptCounts.external,
    failures: documentScriptFailures,
  };
}
function documentScriptReport(snapshot) {
  if (!documentScriptsMode) return undefined;
  return {
    ...(snapshot?.documentMutations ?? documentMutationEvidence()),
    executedInlineScriptCount: documentScriptCounts.inline,
    executedExternalScriptCount: documentScriptCounts.external,
    ...(documentScriptCounts.deferred ? { executedDeferredScriptCount: documentScriptCounts.deferred } : {}),
    failures: documentScriptFailures,
  };
}
function metricsReport(elementCount) {
  return {
    wallMs: Math.round((performance.now() - started) * 100) / 100,
    rssBytes: process.memoryUsage().rss,
    maxRssBytes: process.resourceUsage().maxRSS * 1024,
    elementCount,
  };
}
// Collecting evidence reads application objects, so the order of these fields is
// part of the behavior: a getter behind `probe` runs before `mount` is read.
function executionResult(dialog, progress) {
  const incompleteFrom = earliestUnfinishedStateTime();
  const final = {
    media: serializeMediaEvidence(),
    stylesheets: collectStylesheets(),
    canvases: collectCanvases(),
    tree: serializeDocumentTree(),
  };
  const offered = offerTimeStates(incompleteFrom);
  const selectionError = timeStateSelectionError(offered.times);
  const snapshot = selectionError === null ? selectedTimeSnapshot : null;
  const report = documentReport(snapshot, final);
  const fatalError = moduleError ?? uncaughtErrors[0] ?? null;
  const lookups = snapshot?.boxLookups ?? settledBoxLookups();
  const reads = bindReadsToNodes(snapshot?.measurementReads ?? measurementReads, lookups);
  return {
    textProbes: textProbeReport(),
    readTimeSnapshot: readTimeSnapshot && dimensionWrites.length ? readTimeSnapshot : undefined,
    input: inputReport(),
    determinism: determinismReport(),
    settledUrl: report.settledUrl,
    location: report.location,
    routing: snapshot?.routing ?? documentRouting(report.location),
    settled: settleTime !== null,
    completedWithoutFatalError: fatalError === null,
    failure: failureReport(fatalError, report.elementCount),
    moduleError,
    lifecycle: lifecycleEvidence,
    uncaughtErrors,
    errors,
    missingBrowserApis,
    network: snapshot?.network ?? network,
    clipboard,
    modules: [...moduleCache.keys()],
    probe: probeOutput(),
    mount: snapshot?.mount ?? mountEvidence(),
    storageReads: snapshot?.storageReads ?? runtimeStorageReads,
    html: report.html,
    preferredColorScheme,
    scriptAnimationCount: snapshot?.scriptAnimationCount ?? scriptAnimationCount,
    scriptEffects: snapshot?.scriptEffects ?? scriptEffects(),
    images: report.images,
    canvases: report.canvases,
    tree: report.tree,
    dialogActivation: dialog?.evidence(),
    stylesheets: report.stylesheets,
    fontFaces: snapshot?.fontFaces ?? fontFaceEvidence(),
    measurementReads: measurementReport(snapshot, lookups, reads),
    timerDrain: progress.timerDrain,
    settle: { quietMs: SETTLE_QUIET_MS, virtualTime: settleTime, pendingTimers: virtualTimers.size },
    timeStates: timeStateReport(snapshot, offered, selectionError, incompleteFrom),
    viewportScrollThrough: progress.viewportScrollThrough,
    shellScripts: shellScriptReport(),
    documentScripts: documentScriptReport(snapshot),
    metrics: metricsReport(report.elementCount),
    memory: memoryEvidence(),
  };
}
async function writeResult(result) {
  await memoryCheckpoint('output');
  result.memory = memoryEvidence();
  result.artifactReads = artifactConflict ? null : [...artifactReads.values()];
  mkdirSync(path.dirname(out), { recursive: true });
  writeFileSync(out, `${JSON.stringify(result)}\n`);
  window.close();
  console.log(JSON.stringify({ out, settled: result.settled, completedWithoutFatalError: result.completedWithoutFatalError, elements: result.metrics.elementCount, wallMs: result.metrics.wallMs, maxRssBytes: result.metrics.maxRssBytes, moduleError: moduleError?.message, pendingNetwork: result.network.pending.length }));
}
await hostTaskBoundary();
await memoryCheckpoint('before-serialization');
documentScriptObserver?.disconnect();
await writeResult(executionResult(mappedDialog, progress));
