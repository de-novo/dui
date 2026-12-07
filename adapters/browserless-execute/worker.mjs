#!/usr/bin/env node
// Sandboxed browserless execution worker. Generic: project-specific bootstrap data is an explicit input.
import { JSDOM, requestInterceptor } from 'jsdom';
import vm from 'node:vm';
import { readFileSync, writeFileSync, mkdirSync, existsSync, realpathSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL, fileURLToPath } from 'node:url';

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
const fixedNow = Number(opt('--fixed-now') ?? 1735689600000); // 2025-01-01T00:00:00Z
const seed = Number(opt('--seed') ?? 0x762762);
const statePath = opt('--state-json');
const entryOverride = opt('--module');
const bootstrapPath = opt('--bootstrap-js');
const measurementsPath = opt('--measurements');
const probeGlobalName = opt('--probe-global');
const documentScriptsMode = process.argv.includes('--document-scripts');
const shellClassicScriptsMode = process.argv.includes('--shell-classic-scripts');
const projectRoot = opt('--project-root') ? path.resolve(opt('--project-root')) : null;
if (!htmlPath) {
  console.error('usage: execute-browserless.mjs --html index.html --root DIR [--module assets/x.js] [--state-json state.json] [--bootstrap-js bootstrap.js] --out dom.json');
  process.exit(2);
}
const started = performance.now();
const html = readFileSync(htmlPath, 'utf8');
const state = statePath ? JSON.parse(readFileSync(statePath, 'utf8')) : {};
const rootReal = realpathSync(root);

function insideRoot(file, base = rootReal) {
  let real;
  try {
    real = realpathSync(file);
  } catch {
    real = path.normalize(file);
  }
  return real === base || real.startsWith(base + path.sep);
}

const localResourceInterceptor = requestInterceptor(async (request) => {
  const file = resolveLocal(request.url);
  if (file) {
    try {
      return new Response(readFileSync(file), { status: 200 });
    } catch {
      return new Response(null, { status: 404 });
    }
  }
  const declared = resourceEntry(request.url);
  if (declared && typeof declared === 'object' && typeof declared.body === 'string') {
    return new Response(declared.body, { status: 200 });
  }
  return new Response(null, { status: 404 });
});

const dom = new JSDOM(html, {
  url: baseUrl,
  runScripts: 'outside-only',
  pretendToBeVisual: true,
  resources: { interceptors: [localResourceInterceptor] },
});
const { window } = dom;
const context = dom.getInternalVMContext();
const missingBrowserApis = [];
const errors = [];
const uncaughtErrors = [];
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
const routingEvidence = {
  hashchangeListeners: 0,
  popstateListeners: 0,
  hashHistoryCalls: 0,
  pathHistoryCalls: 0,
  initialHash: window.location?.hash ?? '',
  initialPathname: window.location?.pathname ?? '/',
};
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
// Errors the module loader raises itself because a requested module file cannot be
// loaded (missing, or outside the artifact root). They carry a structured phase so the
// host never classifies failures by message text.
const moduleLoadErrors = new WeakSet();
function moduleLoadError(message) {
  const error = new Error(message);
  moduleLoadErrors.add(error);
  return error;
}
function serializeError(error, extra = {}) {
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
process.on('uncaughtException', (error) => {
  recordUncaughtError('uncaughtException', error);
});
process.on('unhandledRejection', (reason) => {
  recordUncaughtError('unhandledRejection', reason);
});
const initialStylesheetOwners = new WeakSet(
  [...window.document.querySelectorAll('style, link')].filter((node) => stylesheetOwner(node)),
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
function markCssomModified(sheet) {
  if (sheet && typeof sheet === 'object') cssomModifiedSheets.add(sheet);
}
function sheetOfRule(rule) {
  let current = rule;
  while (current && !current.parentStyleSheet && current.parentRule) current = current.parentRule;
  return current?.parentStyleSheet ?? null;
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
          return original.apply(this, args);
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

// Initial inline-sheet evidence is captured before application code runs. CSSOM
// serialization is compared with the settled serialization so runtime mutations are
// evidence rather than guesses. The raw source range is best-effort provenance used
// only to replace the corresponding map-time rules when the sheet changed.
const initialStyleEvidence = new WeakMap();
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
    sourceStartByte,
    sourceEndByte,
  });
}

function define(name, value) {
  try {
    Object.defineProperty(window, name, { value, configurable: true, writable: true });
  } catch {
    try { window[name] = value; } catch { missingBrowserApis.push(name); }
  }
}

// Deterministic clock and randomness inside the vm context.
const RealDate = window.Date;
class FixedDate extends RealDate {
  constructor(...args) {
    super(...(args.length === 0 ? [fixedNow] : args));
  }
  static now() { return fixedNow; }
}
FixedDate.UTC = RealDate.UTC;
FixedDate.parse = RealDate.parse;
define('Date', FixedDate);
let randomState = seed >>> 0;
function seededUint32() {
  randomState = (randomState + 0x6D2B79F5) >>> 0;
  let z = randomState;
  z = Math.imul(z ^ (z >>> 15), z | 1);
  z ^= z + Math.imul(z ^ (z >>> 7), z | 61);
  return (z ^ (z >>> 14)) >>> 0;
}
function seededRandom() {
  return seededUint32() / 4294967296;
}
const deterministicMath = Object.create(Math);
deterministicMath.random = seededRandom;
define('Math', deterministicMath);

const baseCrypto = globalThis.crypto ?? window.crypto ?? null;
const HEX_BYTES = Array.from({ length: 256 }, (_, index) => index.toString(16).padStart(2, '0'));
const INTEGER_TYPED_ARRAY_TAGS = new Set([
  '[object Int8Array]',
  '[object Uint8Array]',
  '[object Uint8ClampedArray]',
  '[object Int16Array]',
  '[object Uint16Array]',
  '[object Int32Array]',
  '[object Uint32Array]',
  '[object BigInt64Array]',
  '[object BigUint64Array]',
]);
function deterministicGetRandomValues(typedArray) {
  if (!ArrayBuffer.isView(typedArray)) {
    throw new window.TypeError("Failed to execute 'getRandomValues' on 'Crypto': parameter 1 is not of type 'ArrayBufferView'.");
  }
  const tag = Object.prototype.toString.call(typedArray);
  if (!INTEGER_TYPED_ARRAY_TAGS.has(tag)) {
    throw new window.DOMException(
      "Failed to execute 'getRandomValues' on 'Crypto': The provided ArrayBufferView is not an integer array type.",
      'TypeMismatchError',
    );
  }
  if (typedArray.byteLength > 65536) {
    throw new window.DOMException(
      `Failed to execute 'getRandomValues' on 'Crypto': The ArrayBufferView's byte length (${typedArray.byteLength}) exceeds the number of bytes of entropy available via this API (65536).`,
      'QuotaExceededError',
    );
  }
  const bytes = new Uint8Array(typedArray.buffer, typedArray.byteOffset, typedArray.byteLength);
  let index = 0;
  while (index < bytes.length) {
    let word = seededUint32();
    for (let shift = 0; shift < 4 && index < bytes.length; shift += 1) {
      bytes[index] = word & 0xff;
      word >>>= 8;
      index += 1;
    }
  }
  return typedArray;
}
function deterministicRandomUUID() {
  const bytes = deterministicGetRandomValues(new Uint8Array(16));
  bytes[6] = (bytes[6] & 0x0f) | 0x40;
  bytes[8] = (bytes[8] & 0x3f) | 0x80;
  return (
    HEX_BYTES[bytes[0]] + HEX_BYTES[bytes[1]] + HEX_BYTES[bytes[2]] + HEX_BYTES[bytes[3]] + '-' +
    HEX_BYTES[bytes[4]] + HEX_BYTES[bytes[5]] + '-' +
    HEX_BYTES[bytes[6]] + HEX_BYTES[bytes[7]] + '-' +
    HEX_BYTES[bytes[8]] + HEX_BYTES[bytes[9]] + '-' +
    HEX_BYTES[bytes[10]] + HEX_BYTES[bytes[11]] + HEX_BYTES[bytes[12]] + HEX_BYTES[bytes[13]] + HEX_BYTES[bytes[14]] + HEX_BYTES[bytes[15]]
  );
}
const deterministicCrypto = {
  get [Symbol.toStringTag]() {
    return 'Crypto';
  },
  get subtle() {
    return baseCrypto?.subtle;
  },
  getRandomValues: deterministicGetRandomValues,
  randomUUID: deterministicRandomUUID,
};
define('crypto', deterministicCrypto);

// Virtual timers inside the application context. The host event loop stays real;
// application-visible callbacks are queued and drained in increasing virtual time.
let nextTimerId = 1;
let virtualNow = 0;
const virtualTimers = new Map();
// The screen is settled once the document has been quiet for SETTLE_QUIET_MS of virtual
// time. A timer still pending at that moment changes the document at a time a reader may
// or may not have reached (an auto-hide delay, a carousel interval), so whatever it
// changes is time-dependent. Work that finishes before the document goes quiet (boot,
// transitions, debounced first renders) is part of the settled screen.
const SETTLE_QUIET_MS = 500;
let runningTimeDependentCallback = false;
let runningRecurringCallback = false;
let runningAnimationFrame = false;
let lastMutationTime = 0;
let settleTime = null;
function scheduleVirtual(callback, delay, args, repeat, animationFrame = false) {
  if (typeof callback !== 'function') return 0;
  const id = nextTimerId++;
  const ms = Math.max(0, Number(delay) || 0);
  // A frame requested from a frame callback continues an animation loop.
  const recurring = repeat || (animationFrame && runningAnimationFrame);
  virtualTimers.set(id, { callback, args, time: virtualNow + ms, repeat, interval: ms, animationFrame, recurring });
  return id;
}
define('setTimeout', (callback, delay, ...args) => scheduleVirtual(callback, delay, args, false));
define('setInterval', (callback, delay, ...args) => scheduleVirtual(callback, delay, args, true));
define('clearTimeout', (id) => virtualTimers.delete(id));
define('clearInterval', (id) => virtualTimers.delete(id));
define('requestAnimationFrame', (callback) => scheduleVirtual(callback, 16, [], false, true));
define('cancelAnimationFrame', (id) => virtualTimers.delete(id));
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
Object.defineProperty(deterministicPerformance, 'now', { value: () => virtualNow, configurable: true });
if (window.performance?.timeOrigin !== undefined) {
  Object.defineProperty(deterministicPerformance, 'timeOrigin', { value: window.performance.timeOrigin, configurable: true });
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
// Time-dependent DOM state: elements that a callback pending at settle (see
// SETTLE_QUIET_MS) mutates or inserts (with the inserted subtrees) are recorded, so their values
// are reported as time-dependent instead of as a fact about the screen. While the
// document never goes quiet, recurring timers' changes are recorded separately.
const timeMutatedElements = new WeakSet();
const timeInsertedNodes = new WeakSet();
const recurringMutatedElements = new WeakSet();
const recurringInsertedNodes = new WeakSet();
function attributeTimeMutations(records) {
  if (records.length) lastMutationTime = virtualNow;
  const mutated = runningTimeDependentCallback ? timeMutatedElements : runningRecurringCallback ? recurringMutatedElements : null;
  const inserted = runningTimeDependentCallback ? timeInsertedNodes : runningRecurringCallback ? recurringInsertedNodes : null;
  if (!mutated || !inserted) return;
  for (const record of records) {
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
}
// Observed only while a timer callback and its microtask run, so boot work pays nothing.
const timeObserver = new window.MutationObserver(attributeTimeMutations);
const timeObserverOptions = { childList: true, subtree: true, attributes: true, characterData: true };
async function drainVirtualTimers(maxCallbacks = 512) {
  let fired = 0;
  while (virtualTimers.size && fired < maxCallbacks) {
    let chosen = null;
    for (const [id, timer] of virtualTimers) {
      if (!chosen || timer.time < chosen.timer.time || (timer.time === chosen.timer.time && id < chosen.id)) chosen = { id, timer };
    }
    if (!chosen) break;
    virtualTimers.delete(chosen.id);
    if (settleTime === null && chosen.timer.time - lastMutationTime >= SETTLE_QUIET_MS) {
      settleTime = lastMutationTime + SETTLE_QUIET_MS;
    }
    virtualNow = Math.max(virtualNow, chosen.timer.time);
    if (chosen.timer.repeat) {
      chosen.timer.time = virtualNow + chosen.timer.interval;
      virtualTimers.set(chosen.id, chosen.timer);
    }
    fired += 1;
    runningTimeDependentCallback = settleTime !== null && virtualNow >= settleTime;
    runningRecurringCallback = Boolean(chosen.timer.recurring);
    runningAnimationFrame = Boolean(chosen.timer.animationFrame);
    timeObserver.observe(window.document, timeObserverOptions);
    try {
      const args = chosen.timer.animationFrame ? [virtualNow] : chosen.timer.args;
      chosen.timer.callback(...args);
    } catch (error) {
      errors.push(serializeError(error, { type: 'timer-error' }));
    }
    await new Promise((resolve) => queueMicrotask(resolve));
    attributeTimeMutations(timeObserver.takeRecords());
    timeObserver.disconnect();
    runningTimeDependentCallback = false;
    runningRecurringCallback = false;
    runningAnimationFrame = false;
  }
  return { fired, remaining: virtualTimers.size, virtualNow };
}

// Local script/stylesheet resource loads are answered from files. Unknown resources
// never complete. The load event is asynchronous, as in a browser, so listeners
// attached immediately after append still observe it.
const resourceObserver = new window.MutationObserver((records) => {
  for (const record of records) {
    for (const node of record.addedNodes) {
      if (node?.nodeType !== 1 || node.localName !== "link") continue;
      const rel = node.getAttribute("rel") ?? "";
      if (!["stylesheet", "modulepreload", "preload"].includes(rel)) continue;
      const href = node.getAttribute("href");
      const file = href ? resolveLocal(href) : null;
      if (!file) continue;
      setTimeout(() => node.dispatchEvent(new window.Event("load")), 0);
    }
  }
});
resourceObserver.observe(window.document, { childList: true, subtree: true });

// jsdom does not implement the SVG anchor subclass used by framework runtime checks.
// Elements still come from jsdom; this only supplies the missing standard interface identity.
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
if (typeof globalThis.Headers !== "undefined") define("Headers", globalThis.Headers);
if (typeof globalThis.Response !== "undefined") define("Response", globalThis.Response);
if (typeof globalThis.Request !== "undefined") define("Request", sandboxRequestConstructor());

// Browser APIs jsdom deliberately does not implement. These are stubs, not answers:
// observers never fire unless application code explicitly invokes its own callback.
define('innerWidth', width);
define('innerHeight', height);
if (!window.matchMedia) {
  define('matchMedia', (query) => {
    const q = String(query).toLowerCase();
    const max = /max-width\s*:\s*([0-9.]+)px/.exec(q);
    const min = /min-width\s*:\s*([0-9.]+)px/.exec(q);
    const dark = /prefers-color-scheme\s*:\s*dark/.test(q);
    const light = /prefers-color-scheme\s*:\s*light/.test(q);
    let matches = true;
    if (max) matches &&= width <= Number(max[1]);
    if (min) matches &&= width >= Number(min[1]);
    if (dark) matches &&= false;
    if (light) matches &&= true;
    return {
      media: query, matches, onchange: null,
      addEventListener() {}, removeEventListener() {},
      addListener() {}, removeListener() {}, dispatchEvent() { return false; },
    };
  });
}
// Web Animations query (Web Animations 1, Animatable.getAnimations). The sandbox never plays
// CSS transitions, CSS animations or script animations, so no element or document has a running
// animation: the honest answer is an empty list. Code that feature-detects this query before
// running its enter or leave hooks, or that waits for running animations to finish, then takes
// the same path it takes in a browser once those animations are done. `Element.animate` stays
// absent because answering it would mean playing keyframes.
for (const prototype of [window.Element?.prototype, window.Document?.prototype]) {
  if (prototype && typeof prototype.getAnimations !== 'function') {
    Object.defineProperty(prototype, 'getAnimations', {
      configurable: true,
      writable: true,
      value: function getAnimations() { return []; },
    });
  }
}
const layoutMeasurements = (() => {
  if (!measurementsPath) return { round: 0, boxes: {} };
  try {
    const value = JSON.parse(readFileSync(measurementsPath, 'utf8'));
    return {
      round: Number.isFinite(value.round) ? value.round : 0,
      boxes: value.boxes && typeof value.boxes === 'object' ? value.boxes : {},
    };
  } catch {
    return { round: 0, boxes: {} };
  }
})();
const viewportScroll = { x: 0, y: 0 };
const measurementReads = [];
let measurementReadCount = 0;
let measurementReadsTruncated = 0;
const unresolvedMeasurementElements = new WeakMap();
function finiteMeasurement(box) {
  return box && ['x', 'y', 'width', 'height'].every((key) => Number.isFinite(box[key]));
}
function measurementBoxFor(element) {
  const key = xpath(element);
  const box = layoutMeasurements.boxes[key];
  return finiteMeasurement(box) ? { key, box } : { key, box: null };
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
  measurementReadCount += 1;
  if (!found.box) {
    const prior = unresolvedMeasurementElements.get(element) ?? [];
    if (!prior.includes(api)) prior.push(api);
    unresolvedMeasurementElements.set(element, prior);
  }
  if (measurementReads.length < 1024) {
    measurementReads.push({ api, xpath: found.key, status: found.box ? 'known' : 'unknown', answer });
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
function measuredRect(element, api) {
  const found = measurementBoxFor(element);
  const useVisual = found.box && transformNeedsVisualRect(element);
  const box = useVisual && found.box.visualStatus === 'unresolved' ? null : found.box;
  if (!box) {
    recordMeasurementRead(element, api, { ...found, box });
    return unknownRect();
  }
  const visual = useVisual && box.visualStatus !== 'unresolved';
  const rect = rectObject(
    (visual ? (box.visualX ?? box.x) : box.x) - viewportScroll.x,
    (visual ? (box.visualY ?? box.y) : box.y) - viewportScroll.y,
    visual ? (box.visualWidth ?? box.width) : box.width,
    visual ? (box.visualHeight ?? box.height) : box.height,
  );
  recordMeasurementRead(element, api, { ...found, box }, rectMeasurementAnswer(rect));
  return rect;
}
function measuredNumber(element, api, pick) {
  const found = measurementBoxFor(element);
  const value = found.box ? pick(found.box) : NaN;
  recordMeasurementRead(element, api, found, roundedMeasurement(value));
  return value;
}
function installMeasurementBridge() {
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
      value() { return [measuredRect(this, 'getClientRects')]; },
    });
  }
  const numberProperties = {
    clientWidth: (box) => box.clientWidth ?? box.width,
    clientHeight: (box) => box.clientHeight ?? box.height,
    clientLeft: (box) => box.border?.left ?? 0,
    clientTop: (box) => box.border?.top ?? 0,
    offsetWidth: (box) => box.width,
    offsetHeight: (box) => box.height,
  };
  for (const prototype of prototypes) {
    for (const [name, pick] of Object.entries(numberProperties)) {
      Object.defineProperty(prototype, name, {
        configurable: true,
        get() { return measuredNumber(this, name, pick); },
      });
    }
    for (const name of ['offsetLeft', 'offsetTop', 'scrollWidth', 'scrollHeight']) {
      Object.defineProperty(prototype, name, {
        configurable: true,
        get() {
          const found = measurementBoxFor(this);
          recordMeasurementRead(this, name, { ...found, box: null });
          return NaN;
        },
      });
    }
  }
  class LayoutResizeObserver {
    constructor(callback) {
      this.callback = callback;
      this.observed = new Set();
    }
    observe(element) {
      if (!element || this.observed.has(element)) return;
      this.observed.add(element);
      queueMicrotask(() => this.deliver(element, true));
    }
    unobserve(element) {
      this.observed.delete(element);
    }
    disconnect() {
      this.observed.clear();
    }
    takeRecords() { return []; }
    deliver(element) {
      if (!this.observed.has(element)) return;
      const found = measurementBoxFor(element);
      const box = found.box;
      const contentRect = box
        ? rectObject(
            box.contentX ?? box.x,
            box.contentY ?? box.y,
            box.contentWidth ?? box.width,
            box.contentHeight ?? box.height,
          )
        : unknownRect();
      recordMeasurementRead(element, 'ResizeObserver', found, rectMeasurementAnswer(contentRect));
      const borderBoxSize = [{ inlineSize: box?.width ?? NaN, blockSize: box?.height ?? NaN }];
      const contentBoxSize = [{ inlineSize: contentRect.width, blockSize: contentRect.height }];
      try {
        this.callback([{
          target: element,
          contentRect,
          borderBoxSize,
          contentBoxSize,
          devicePixelContentBoxSize: contentBoxSize,
        }], this);
      } catch (error) {
        errors.push(serializeError(error, { type: 'resize-observer-error' }));
      }
    }
  }
  define('ResizeObserver', LayoutResizeObserver);
}
installMeasurementBridge();

function intersectionRectFor(element, api) {
  const found = measurementBoxFor(element);
  const useVisual = found.box && transformNeedsVisualRect(element);
  const box = useVisual && found.box.visualStatus === 'unresolved' ? null : found.box;
  if (!box) {
    recordMeasurementRead(element, api, { ...found, box });
    return null;
  }
  const visual = useVisual && box.visualStatus !== 'unresolved';
  const rect = rectObject(
    (visual ? (box.visualX ?? box.x) : box.x) - viewportScroll.x,
    (visual ? (box.visualY ?? box.y) : box.y) - viewportScroll.y,
    visual ? (box.visualWidth ?? box.width) : box.width,
    visual ? (box.visualHeight ?? box.height) : box.height,
  );
  recordMeasurementRead(element, api, { ...found, box }, rectMeasurementAnswer(rect));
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
  if (!targetRect) return { status: 'unknown' };
  let rootRect;
  if (root && root.nodeType === 1 && root !== window.document.documentElement) {
    rootRect = intersectionRectFor(root, `${api}:root`);
  } else {
    rootRect = rectObject(0, 0, width, height);
  }
  if (!rootRect) return { status: 'unknown' };
  const margin = parseIntersectionMargin(rootMargin, rootRect);
  if (!margin) return { status: 'unknown' };
  const expandedRoot = rectObject(
    rootRect.x - margin.left,
    rootRect.y - margin.top,
    rootRect.width + margin.left + margin.right,
    rootRect.height + margin.top + margin.bottom,
  );
  const intersectionRect = rectangleIntersection(targetRect, expandedRoot);
  const targetArea = targetRect.width * targetRect.height;
  const intersectionArea = intersectionRect.width * intersectionRect.height;
  const edgeIntersecting = intersectionRect.width >= 0 && intersectionRect.height >= 0
    && targetRect.left <= expandedRoot.right && targetRect.right >= expandedRoot.left
    && targetRect.top <= expandedRoot.bottom && targetRect.bottom >= expandedRoot.top;
  const intersectionRatio = targetArea > 0 ? Math.min(1, intersectionArea / targetArea) : 0;
  return {
    status: edgeIntersecting ? 'intersecting' : 'not-intersecting',
    targetRect,
    rootRect: expandedRoot,
    intersectionRect,
    intersectionRatio,
    isIntersecting: edgeIntersecting,
  };
}
const intersectionObservers = new Set();
class LayoutIntersectionObserver {
  constructor(callback, options = {}) {
    this.callback = callback;
    this.root = options?.root ?? null;
    this.rootMargin = options?.rootMargin ?? '0px';
    this.thresholds = Array.isArray(options?.threshold)
      ? options.threshold.map(Number).filter(Number.isFinite)
      : [Number(options?.threshold ?? 0)].filter(Number.isFinite);
    if (!this.thresholds.length) this.thresholds = [0];
    this.observed = new Set();
    this.signatures = new Map();
    intersectionObservers.add(this);
  }
  observe(element) {
    if (!element || this.observed.has(element)) return;
    this.observed.add(element);
    queueMicrotask(() => this.deliver(element));
  }
  unobserve(element) {
    this.observed.delete(element);
  }
  disconnect() {
    this.observed.clear();
    intersectionObservers.delete(this);
  }
  takeRecords() { return []; }
  deliver(element, force = false) {
    if (!this.observed.has(element)) return;
    const result = computeIntersection(element, this.root, this.rootMargin, 'IntersectionObserver');
    if (result.status === 'unknown') return;
    const isIntersecting = result.isIntersecting;
    const thresholdIndex = this.thresholds.filter((threshold) => result.intersectionRatio >= threshold).at(-1) ?? -1;
    const signature = `${isIntersecting}:${thresholdIndex}:${Math.round(result.intersectionRatio * 1000)}`;
    if (!force && this.signatures.get(element) === signature) return;
    this.signatures.set(element, signature);
    const entry = {
      time: 0,
      target: element,
      boundingClientRect: result.targetRect,
      rootBounds: result.rootRect,
      intersectionRect: result.intersectionRect,
      intersectionRatio: result.intersectionRatio,
      isIntersecting,
    };
    try {
      this.callback([entry], this);
    } catch (error) {
      errors.push(serializeError(error, { type: 'intersection-observer-error' }));
    }
  }
}
define('IntersectionObserver', LayoutIntersectionObserver);
if (!window.MutationObserver) missingBrowserApis.push('MutationObserver');

const imageStates = new WeakMap();
const imageNetworkLedger = new Set();
function imageEvidenceState(element) {
  return imageStates.get(element) ?? { status: 'pending', intersection: 'unknown', reason: 'not-requested' };
}
function serializedImageEvidence(element) {
  const state = imageEvidenceState(element);
  return {
    src: state.src,
    srcset: state.srcset,
    loading: state.loading,
    status: state.status,
    intersection: state.intersection,
    reason: state.reason,
    naturalWidth: state.status === 'loaded' ? state.width : 0,
    naturalHeight: state.status === 'loaded' ? state.height : 0,
  };
}
function noteImageNetwork(status, url, extra = {}) {
  const key = `${status}\0${url}\0${extra.source ?? ''}`;
  if (imageNetworkLedger.has(key)) return;
  imageNetworkLedger.add(key);
  network[status].push({ url, type: 'image', ...extra });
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
function imageDimensions(bytes, type) {
  if (!bytes?.length) return null;
  if (type?.includes('png')) return pngImageDimensions(bytes);
  if (type?.includes('gif')) return gifImageDimensions(bytes);
  if (type?.includes('jpeg') || type?.includes('jpg')) return jpegImageDimensions(bytes);
  if (type?.includes('svg')) return svgImageDimensions(bytes);
  return pngImageDimensions(bytes) ?? gifImageDimensions(bytes) ?? jpegImageDimensions(bytes) ?? svgImageDimensions(bytes);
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
function settleImage(element, token, outcome) {
  const state = imageStates.get(element);
  if (!state || state.token !== token) return;
  if (outcome.loaded) {
    state.status = 'loaded';
    state.width = outcome.dimensions?.width ?? 0;
    state.height = outcome.dimensions?.height ?? 0;
    state.reason = outcome.dimensions ? 'loaded' : 'loaded-dimensions-unknown';
    element.dispatchEvent(new window.Event('load'));
  } else if (outcome.failed) {
    state.status = 'failed';
    state.reason = outcome.reason ?? 'failed';
    element.dispatchEvent(new window.Event('error'));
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
      const bytes = readFileSync(local);
      noteImageNetwork('answered', src, { source: 'local-file', file: local });
      outcome = { loaded: true, dimensions: imageDimensions(bytes, contentType(local)) };
    } catch {
      outcome = { failed: true, reason: 'local-file-unreadable' };
    }
  } else if (declaredExact === 'loaded') {
    noteImageNetwork('answered', src, { source: 'declared' });
    outcome = { loaded: true, dimensions: null };
  } else {
    noteImageNetwork('pending', src, { source: declaredExact === 'unknown' ? 'declared-unknown' : 'unavailable' });
    return;
  }
  scheduleVirtual(() => settleImage(element, token, outcome), 0, [], false);
}
function processImage(element) {
  if (!element || element.localName !== 'img') return;
  const src = element.getAttribute('src') ?? '';
  const srcset = element.getAttribute('srcset') ?? '';
  const loading = (element.getAttribute('loading') ?? '').toLowerCase();
  const prior = imageStates.get(element);
  if (prior?.src === src && prior?.srcset === srcset && prior?.loading === loading) return;
  const token = (prior?.token ?? 0) + 1;
  const state = {
    token,
    src,
    srcset,
    loading,
    status: 'pending',
    intersection: loading === 'lazy' ? 'unknown' : 'not-applicable',
    reason: src ? 'pending' : 'no-src',
    width: 0,
    height: 0,
  };
  imageStates.set(element, state);
  if (!src && !srcset) return;
  if (srcset) {
    state.reason = 'srcset-selection-unknown';
    return;
  }
  if (loading === 'lazy') {
    const intersection = computeIntersection(element, null, '0px', 'lazy-image');
    state.intersection = intersection.status;
    if (intersection.status !== 'intersecting') {
      state.reason = intersection.status === 'unknown' ? 'intersection-unknown' : 'outside-viewport';
      return;
    }
  }
  requestImage(element, src, token);
}
if (window.HTMLImageElement) {
  for (const [name, pick] of Object.entries({
    complete(element, state) { return !state.src || state.status === 'loaded' || state.status === 'failed'; },
    naturalWidth(element, state) { return state.status === 'loaded' ? state.width : 0; },
    naturalHeight(element, state) { return state.status === 'loaded' ? state.height : 0; },
    currentSrc(element, state) { return state.src ? new URL(state.src, baseUrl).href : ''; },
  })) {
    Object.defineProperty(window.HTMLImageElement.prototype, name, {
      configurable: true,
      get() { return pick(this, imageEvidenceState(this)); },
    });
  }
  const imageObserver = new window.MutationObserver((records) => {
    for (const record of records) {
      if (record.type === 'attributes' && record.target?.localName === 'img') processImage(record.target);
      for (const node of record.addedNodes ?? []) {
        if (node?.nodeType !== 1) continue;
        if (node.localName === 'img') processImage(node);
        if (node.querySelectorAll) for (const image of node.querySelectorAll('img')) processImage(image);
      }
    }
  });
  imageObserver.observe(window.document, {
    childList: true,
    subtree: true,
    attributes: true,
    attributeFilter: ['src', 'srcset', 'loading'],
  });
  for (const image of window.document.querySelectorAll('img')) processImage(image);
}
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
function canvasFontSize(font) {
  const match = /(?:^|\s)([0-9]*\.?[0-9]+)(px|pt|rem|em)?(?:\s|$)/.exec(String(font ?? ""));
  if (!match) return 10;
  const value = Number(match[1]);
  if (match[2] === "pt") return (value * 4) / 3;
  if (match[2] === "rem" || match[2] === "em") return value * 16;
  return value;
}
function recordDeterministicMeasurement(element, api, rect) {
  measurementReadCount += 1;
  if (measurementReads.length < 1024) {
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
  const fontSize = measurementFontSize(element);
  const text = element.textContent ?? "";
  const widthValue = deterministicTextWidth(text, fontSize);
  const anchor = element.getAttribute("text-anchor") ?? "start";
  const x =
    svgNumber(element, "x") -
    (anchor === "middle" ? widthValue / 2 : anchor === "end" ? widthValue : 0);
  const y = svgNumber(element, "y") - fontSize;
  return rectFrom(x, y, widthValue, fontSize * 1.2);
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
      const rect = svgBBoxWithTransform(this);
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

// jsdom has no raster canvas. The execution spike needs the DOM tree, not pixels;
// a bounded no-op drawing context lets canvas libraries finish their initial commit;
// text measurement uses the deterministic host metric recorded above.
function canvasContextStub(canvas) {
  const base = {
    canvas,
    measureText: (text) => ({ width: deterministicTextWidth(text, canvasFontSize(base.font)) }),
    createImageData: (w = 0, h = 0) => ({ width: w, height: h, data: new Uint8ClampedArray(Math.max(0, w * h * 4)) }),
    getImageData: (x, y, w = 0, h = 0) => ({ width: w, height: h, data: new Uint8ClampedArray(Math.max(0, w * h * 4)) }),
    createLinearGradient: () => ({ addColorStop() {} }),
    createRadialGradient: () => ({ addColorStop() {} }),
    createPattern: () => null,
    getLineDash: () => [],
  };
  return new Proxy(base, {
    get(target, prop) {
      if (prop in target) return target[prop];
      if (prop === Symbol.toPrimitive) return () => 0;
      const value = () => undefined;
      target[prop] = value;
      return value;
    },
    set(target, prop, value) { target[prop] = value; return true; },
  });
}
if (window.HTMLCanvasElement) {
  Object.defineProperty(window.HTMLCanvasElement.prototype, "getContext", {
    configurable: true,
    value(kind) { return kind === "2d" ? canvasContextStub(this) : null; },
  });
}
if (!window.OffscreenCanvas) {
  define('OffscreenCanvas', class OffscreenCanvas {
    constructor(width, height) { this.width = width; this.height = height; }
    getContext(kind) { return kind === "2d" ? canvasContextStub(this) : null; }
  });
}
function pageScrollHeight() {
  let bottom = 0;
  for (const box of Object.values(layoutMeasurements.boxes)) {
    if (Number.isFinite(box?.y) && Number.isFinite(box?.height)) bottom = Math.max(bottom, box.y + box.height);
  }
  return bottom;
}
function notifyViewportScroll() {
  for (const observer of intersectionObservers) {
    for (const element of observer.observed) observer.deliver(element);
  }
}
function setViewportScroll(x, y) {
  viewportScroll.x = Math.max(0, Number(x) || 0);
  viewportScroll.y = Math.max(0, Number(y) || 0);
  try { window.dispatchEvent(new window.Event('scroll')); } catch { /* listener errors are reported by jsdom */ }
  notifyViewportScroll();
}
define('scrollTo', (xOrOptions, yValue) => {
  if (typeof xOrOptions === 'object' && xOrOptions !== null) setViewportScroll(xOrOptions.left, xOrOptions.top);
  else setViewportScroll(xOrOptions, yValue);
});
Object.defineProperty(window, 'scrollX', { configurable: true, get: () => viewportScroll.x });
Object.defineProperty(window, 'scrollY', { configurable: true, get: () => viewportScroll.y });
Object.defineProperty(window, 'pageXOffset', { configurable: true, get: () => viewportScroll.x });
Object.defineProperty(window, 'pageYOffset', { configurable: true, get: () => viewportScroll.y });
async function scrollViewportThrough() {
  if (!intersectionObservers.size) return { scrolled: false, positions: 0, scrollHeight: 0 };
  const scrollHeight = pageScrollHeight();
  const maximum = Math.max(0, scrollHeight - height);
  if (maximum <= 0) return { scrolled: false, positions: 0, scrollHeight };
  const step = Math.max(200, Math.floor(height / 2));
  let positions = 0;
  for (let y = 0; y < maximum; y += step) {
    setViewportScroll(0, y);
    positions += 1;
    await drainVirtualTimers(64);
    await new Promise((resolve) => queueMicrotask(resolve));
  }
  setViewportScroll(0, maximum);
  positions += 1;
  await drainVirtualTimers(64);
  await new Promise((resolve) => queueMicrotask(resolve));
  setViewportScroll(0, 0);
  await drainVirtualTimers(64);
  await new Promise((resolve) => queueMicrotask(resolve));
  return { scrolled: true, positions, scrollHeight };
}
if (!window.getComputedStyle) missingBrowserApis.push('getComputedStyle');

function storageValues(area) {
  return state.environment?.[area] ?? state[area] ?? (area === 'storage' ? state.environment?.storage ?? {} : {});
}
for (const [key, value] of Object.entries(storageValues('storage'))) {
  window.localStorage.setItem(key, String(value));
}
for (const [key, value] of Object.entries(storageValues('sessionStorage'))) {
  window.sessionStorage.setItem(key, String(value));
}
for (const [name, value] of Object.entries(state.environment?.cookies ?? state.cookies ?? {})) {
  window.document.cookie = `${name}=${String(value)}; path=/`;
}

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
if (typeof state.environment?.navigatorOnLine === "boolean") {
  Object.defineProperty(window.navigator, "onLine", { value: state.environment.navigatorOnLine, configurable: true });
}
if (state.environment?.language) {
  Object.defineProperty(window.navigator, 'language', { value: state.environment.language, configurable: true });
  Object.defineProperty(window.navigator, 'languages', { value: [state.environment.language], configurable: true });
}


// Runtime provenance evidence. Creation stacks are captured without changing the DOM;
// source maps and explicit component markers are evidence inputs, never value fills.
const elementProvenance = new WeakMap();
const shellElements = new WeakSet();
for (const element of window.document.querySelectorAll('*')) shellElements.add(element);
function captureStack() {
  return new Error().stack ?? '';
}
for (const name of ['createElement', 'createElementNS']) {
  const original = window.document[name].bind(window.document);
  window.document[name] = function createWithProvenance(...args) {
    const element = original(...args);
    elementProvenance.set(element, { mechanism: name, stack: captureStack() });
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
          stack: captureStack(),
        });
      }
      return clone;
    },
  });
}

const sourceMapCache = new Map();
const BASE64_CHARS = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';
const VLQ_SHIFTS = BASE64_CHARS.split('').reduce((out, char, index) => {
  out.set(char, index);
  return out;
}, new Map());
function decodeVlq(text, position) {
  let result = 0;
  let shift = 0;
  let continuation = true;
  while (continuation && position.index < text.length) {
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
function decodeMappings(mappings) {
  const lines = [];
  let source = 0;
  let originalLine = 0;
  let originalColumn = 0;
  for (const lineText of mappings.split(';')) {
    let generatedColumn = 0;
    const line = [];
    if (lineText) {
      for (const segmentText of lineText.split(',')) {
        const position = { index: 0 };
        generatedColumn += decodeVlq(segmentText, position);
        const segment = [generatedColumn];
        if (position.index < segmentText.length) {
          source += decodeVlq(segmentText, position);
          originalLine += decodeVlq(segmentText, position);
          originalColumn += decodeVlq(segmentText, position);
          segment.push(source, originalLine, originalColumn);
        }
        line.push(segment);
      }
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
    const source = readFileSync(key, 'utf8');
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
          mapText = readFileSync(resolved, 'utf8');
        }
      }
    } else if (insideRoot(mapFile) && existsSync(mapFile)) {
      mapText = readFileSync(mapFile, 'utf8');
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
  let high = row.length - 1;
  let answer = -1;
  while (low <= high) {
    const middle = (low + high) >> 1;
    if (row[middle][0] <= generatedColumn) {
      answer = middle;
      low = middle + 1;
    } else {
      high = middle - 1;
    }
  }
  const segment = answer >= 0 ? row[answer] : row[0];
  if (!segment || segment.length < 4) return null;
  return {
    file: map.sources[segment[1]],
    line: segment[2] + 1,
    column: segment[3] + 1,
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
  const generated = created ? firstArtifactFrame(created.stack) : null;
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

function contentType(file) {
  if (file.endsWith('.json')) return 'application/json';
  if (file.endsWith('.js') || file.endsWith('.mjs')) return 'text/javascript';
  if (file.endsWith('.css')) return 'text/css';
  if (file.endsWith('.png')) return 'image/png';
  if (file.endsWith('.svg')) return 'image/svg+xml';
  if (file.endsWith('.wasm')) return 'application/wasm';
  return 'application/octet-stream';
}
function resolveLocal(urlText) {
  let url;
  const documentBase = typeof window !== 'undefined' && window.document?.baseURI ? window.document.baseURI : baseUrl;
  try { url = new URL(urlText, documentBase); } catch { return null; }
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
  const candidates = [
    path.join(root, relative),
    path.join(root, 'dist', relative),
  ];
  for (const candidate of candidates) {
    const normalized = path.normalize(candidate);
    if (!insideRoot(normalized)) continue;
    if (existsSync(normalized) && !normalized.endsWith(path.sep)) return realpathSync(normalized);
  }
  return null;
}
function withResponseUrl(response, url) {
  Object.defineProperty(response, 'url', { value: url, configurable: true, enumerable: true });
  const originalClone = response.clone.bind(response);
  Object.defineProperty(response, 'clone', {
    value: () => withResponseUrl(originalClone(), url),
    configurable: true,
    writable: true,
  });
  return response;
}
function responseFor(file) {
  const bytes = readFileSync(file);
  return withResponseUrl(
    new globalThis.Response(bytes, {
      status: 200,
      headers: { 'content-type': contentType(file) },
    }),
    pathToFileURL(file).href,
  );
}
function resourceEntry(urlText) {
  const resources = state.environment?.resources ?? state.resources ?? {};
  let absolute;
  let pathname = null;
  try {
    absolute = new URL(urlText, baseUrl).href;
    pathname = new URL(absolute).pathname;
  } catch {
    absolute = String(urlText);
  }
  for (const key of [absolute, pathname, String(urlText)]) {
    if (key && Object.prototype.hasOwnProperty.call(resources, key)) return resources[key];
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
function answerDeclaredResource(urlText) {
  const exact = resourceEntry(urlText);
  if (exact === 'failed') return { failed: true };
  if (exact === 'unknown') return { unknown: true };
  if (exact && typeof exact === 'object' && 'body' in exact) {
    return { response: declaredResponse(exact, urlText) };
  }
  return {};
}
async function controlledFetch(input, init = {}) {
  const urlText = typeof input === 'string' ? input : input?.url ?? String(input);
  const declared = answerDeclaredResource(new URL(urlText, baseUrl).href) ;
  const local = resolveLocal(urlText);
  if (declared.response) {
    network.answered.push({ url: urlText, source: 'declared', provenance: 'mock' });
    return declared.response;
  }
  if (local) {
    network.answered.push({ url: urlText, source: 'local-file', file: local });
    return responseFor(local);
  }
  if (declared.failed) {
    network.failed.push({ url: urlText, source: 'declared' });
    throw new TypeError('fetch failed (declared resource failure)');
  }
  network.pending.push({ url: urlText, init: { method: init?.method ?? input?.method ?? 'GET' } });
  return new Promise(() => {});
}
define('fetch', controlledFetch);
if (typeof window.EventTarget !== 'undefined') {
  class ControlledXHR extends window.EventTarget {
    constructor() {
      super();
      this.readyState = 0;
      this.status = 0;
      this.statusText = '';
      this.response = null;
      this.responseText = '';
      this.responseType = '';
      this.timeout = 0;
      this.withCredentials = false;
      this.onload = null;
      this.onerror = null;
      this.onreadystatechange = null;
      this.upload = new window.EventTarget();
    }
    open(method, url) {
      this.__duiMethod = String(method ?? 'GET');
      this.__duiUrl = String(url);
      this.readyState = 1;
    }
    setRequestHeader() {}
    getAllResponseHeaders() { return this.__duiContentType ? `content-type: ${this.__duiContentType}\r\n` : ''; }
    getResponseHeader(name) { return String(name).toLowerCase() === 'content-type' ? (this.__duiContentType ?? null) : null; }
    __dispatch(type) {
      const event = new window.Event(type);
      this.dispatchEvent(event);
      const handler = this[`on${type}`];
      if (typeof handler === 'function') handler.call(this, event);
    }
    __complete(status, text, contentType) {
      this.readyState = 4;
      this.status = status;
      this.responseText = text;
      this.response = this.responseType === 'json' && text ? JSON.parse(text) : text;
      this.__duiContentType = contentType;
      this.__dispatch('readystatechange');
      this.__dispatch('load');
    }
    send() {
      const urlText = this.__duiUrl ?? '';
      const absolute = new URL(urlText, baseUrl).href;
      const declared = answerDeclaredResource(absolute);
      const local = resolveLocal(urlText);
      if (declared.response) {
        network.answered.push({ url: urlText, type: 'XMLHttpRequest', source: 'declared', provenance: 'mock' });
        queueMicrotask(async () => this.__complete(200, await declared.response.text(), declared.response.headers.get('content-type')));
        return;
      }
      if (local) {
        network.answered.push({ url: urlText, type: 'XMLHttpRequest', source: 'local-file', file: local });
        queueMicrotask(() => this.__complete(200, readFileSync(local).toString('utf8'), contentType(local)));
        return;
      }
      if (declared.failed) {
        network.failed.push({ url: urlText, type: 'XMLHttpRequest', source: 'declared' });
        queueMicrotask(() => this.__dispatch('error'));
        return;
      }
      network.pending.push({ url: urlText, type: 'XMLHttpRequest', method: this.__duiMethod ?? 'GET' });
      // Unknown resources stay pending: no ready state or event is invented.
    }
    abort() {}
  }
  define('XMLHttpRequest', ControlledXHR);
}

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
PendingWebSocket.CONNECTING = 0;
PendingWebSocket.OPEN = 1;
PendingWebSocket.CLOSING = 2;
PendingWebSocket.CLOSED = 3;
define('WebSocket', PendingWebSocket);
class PendingEventSource extends window.EventTarget {
  constructor(url) {
    super();
    this.url = String(url);
    this.readyState = 0;
    network.pending.push({ url: this.url, type: 'EventSource' });
  }
  close() { this.readyState = 2; }
}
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
const secureContext = isPotentiallyTrustworthyUrl(window.location?.href ?? baseUrl);
try {
  Object.defineProperty(window, 'isSecureContext', {
    value: secureContext,
    enumerable: true,
    configurable: true,
  });
} catch {
  define('isSecureContext', secureContext);
}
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

// Standard CSS Font Loading API (FontFace / document.fonts FontFaceSet).
// Deterministic in-memory set: no live font network fetches or rasterizer.
if (typeof window.FontFace === 'undefined') {
  class SandboxFontFace {
    constructor(family, source, descriptors = {}) {
      this.family = String(family);
      this.source = source;
      this.style = descriptors?.style ?? 'normal';
      this.weight = descriptors?.weight ?? 'normal';
      this.stretch = descriptors?.stretch ?? 'normal';
      this.unicodeRange = descriptors?.unicodeRange ?? 'U+0-10FFFF';
      this.variant = descriptors?.variant ?? 'normal';
      this.featureSettings = descriptors?.featureSettings ?? 'normal';
      this.variationSettings = descriptors?.variationSettings ?? 'normal';
      this.display = descriptors?.display ?? 'auto';
      this.status = 'unloaded';
      this.loaded = window.Promise.resolve(this);
    }
    load() {
      this.status = 'loaded';
      return this.loaded;
    }
  }
  define('FontFace', SandboxFontFace);
}
if (!window.document.fonts) {
  const FontFaceSetBase = window.EventTarget ?? class {};
  class SandboxFontFaceSet extends FontFaceSetBase {
    constructor() {
      super();
      this._faces = new Set();
      this.status = 'loaded';
      this.onloading = null;
      this.onloadingdone = null;
      this.onloadingerror = null;
      this.ready = window.Promise.resolve(this);
    }
    get [Symbol.toStringTag]() {
      return 'FontFaceSet';
    }
    get size() {
      return this._faces.size;
    }
    add(font) {
      this._faces.add(font);
      return this;
    }
    delete(font) {
      return this._faces.delete(font);
    }
    clear() {
      this._faces.clear();
    }
    has(font) {
      return this._faces.has(font);
    }
    forEach(callback, thisArg) {
      this._faces.forEach((face) => callback.call(thisArg, face, face, this));
    }
    entries() {
      return this._faces.entries();
    }
    keys() {
      return this._faces.keys();
    }
    values() {
      return this._faces.values();
    }
    [Symbol.iterator]() {
      return this._faces[Symbol.iterator]();
    }
    check() {
      return true;
    }
    load() {
      return window.Promise.resolve([]);
    }
  }
  define('FontFaceSet', SandboxFontFaceSet);
  const fontFaceSet = new SandboxFontFaceSet();
  try {
    Object.defineProperty(window.document, 'fonts', {
      configurable: true,
      enumerable: true,
      get() {
        return fontFaceSet;
      },
    });
  } catch { /* document.fonts remains unavailable */ }
}

// Standard ephemeral in-memory IndexedDB API (IDBFactory / IDBKeyRange),
// parallel to jsdom's ephemeral localStorage and sessionStorage.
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
function nodeText(element) {
  let text = '';
  for (const child of element.childNodes) {
    if (child.nodeType === 3) text += child.nodeValue;
  }
  return text.trim().replace(/\s+/g, ' ');
}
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
function serializeElements() {
  const result = [];
  const visit = (element, depth) => {
    const attrs = {};
    for (const attr of element.attributes) attrs[attr.name] = attr.value;
    result.push({
      index: result.length,
      tag: element.localName,
      id: element.id || undefined,
      classes: (element.getAttribute('class') ?? '').split(/\s+/).filter(Boolean),
      attributes: attrs,
      text: nodeText(element),
      xpath: xpath(element),
      image: element.localName === 'img' ? serializedImageEvidence(element) : undefined,
      provenance: provenanceFor(element),
      depth,
    });
    for (const child of element.children) visit(child, depth + 1);
  };
  for (const child of window.document.documentElement.children) visit(child, 0);
  return result;
}

function serializeNode(node, insertedByTimer = false) {
  if (node.nodeType === 3) {
    return { kind: 'text', value: node.nodeValue ?? '' };
  }
  if (node.nodeType !== 1) return null;
  // A subtree a late callback inserted is time-dependent as a whole; an element whose
  // attributes or text it changed is time-dependent itself.
  const neverSettled = settleTime === null && virtualTimers.size > 0;
  const inserted = insertedByTimer
    || timeInsertedNodes.has(node)
    || (neverSettled && recurringInsertedNodes.has(node));
  const timeDependent = inserted
    || timeMutatedElements.has(node)
    || (neverSettled && recurringMutatedElements.has(node));
  const attrs = {};
  for (const attr of node.attributes) attrs[attr.name] = attr.value;
  if (node.localName === 'input' && (node.type === 'checkbox' || node.type === 'radio')) {
    if (node.checked) attrs.checked = '';
    else delete attrs.checked;
  }
  const measurementReadsForNode = unresolvedMeasurementElements.get(node);
  return {
    kind: 'element',
    tag: node.localName,
    attributes: attrs,
    xpath: xpath(node),
    measurement: measurementReadsForNode ? { status: 'unresolved', reads: measurementReadsForNode } : undefined,
    provenance: provenanceFor(node),
    timeDependent: timeDependent || undefined,
    children: [...node.childNodes].map((child) => serializeNode(child, inserted)).filter(Boolean),
  };
}
function serializeDocumentTree() {
  return serializeNode(window.document.documentElement);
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
    const unsupported = [...rules].some((rule) => rule.type === 3)
      ? '@import in a runtime stylesheet cannot be resolved by the browserless cascade'
      : undefined;
    return { status: 'readable', cssText: parts.join('\n'), ruleCount: parts.length, unsupportedReason: unsupported };
  } catch (error) {
    return { status: 'unreadable', reason: `cssRules could not be serialized: ${error instanceof Error ? error.message : String(error)}` };
  }
}

// CSSOM serialization is lossy: jsdom merges some longhand pairs into names that are not
// CSS properties. A style element's own text is the lossless source of its rules unless
// the sheet was changed through CSSOM (cssomModifiedSheets).
function styleElementEvidence(node, sheet) {
  const evidence = cssomStylesheetText(sheet);
  if (evidence.status !== 'readable' || !sheet || cssomModifiedSheets.has(sheet)) return evidence;
  return { ...evidence, cssText: node.textContent ?? '', source: 'element-text' };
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
  const href = node.getAttribute('href') ?? '';
  const file = href ? resolveLocal(href) : null;
  if (file) {
    try {
      return {
        status: 'readable', source: 'local-file', file,
        cssText: readFileSync(file, 'utf8'),
      };
    } catch (error) {
      return { status: 'unreadable', source: 'local-file', file, reason: `local stylesheet could not be read: ${error instanceof Error ? error.message : String(error)}` };
    }
  }
  const declared = declaredStylesheetText(href);
  if (declared !== null) return { status: 'readable', source: 'declared-resource', cssText: declared };
  const exact = resourceEntry(href) ?? resourceEntry(new URL(href, baseUrl).href);
  if (exact === 'failed') return { status: 'failed', source: 'declared-resource', reason: 'declared stylesheet resource failed' };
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
    const runtimeModified = Boolean(
      initial
        && kind === 'style'
        && initialEvidence
        && initialEvidence.cssText !== evidence.cssText,
    );
    out.push({
      order: index,
      kind,
      href: kind === 'link' ? (node.getAttribute('href') ?? '') : undefined,
      resolvedHref: kind === 'link' && node.getAttribute('href') ? new URL(node.getAttribute('href'), baseUrl).href : undefined,
      ownerXpath: xpath(node),
      media: stylesheetMedia(sheet, node),
      disabled: Boolean(sheet?.disabled ?? node.disabled),
      initial,
      runtimeModified,
      initialCssText: initialEvidence?.cssText,
      initialText: initialEvidence?.textContent,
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
    const relative = path.relative(root, normalized).split(path.sep).join('/');
    return new URL(`/${relative}`, baseUrl).href;
  }
  return asFileUrl(file);
}
function resolveSpecifier(specifier, referrerFile) {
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
function instantiateModule(specifier, referrerFile = null) {
  const resolved = resolveSpecifier(specifier, referrerFile);
  if (/^(node:|https?:|data:|blob:)/.test(resolved)) throw new Error(`unsupported external module ${resolved}`);
  const file = path.normalize(resolved);
  const cached = moduleCache.get(file);
  if (cached) return cached.mod;
  if (!insideRoot(file)) throw moduleLoadError(`module escapes the artifact root: ${file}`);
  if (!existsSync(file)) throw moduleLoadError(`module not found: ${file} (from ${referrerFile ?? 'entry'})`);
  if (/\.css($|\?)/.test(file)) {
    const mod = new vm.SourceTextModule('export default {};', { context, identifier: asFileUrl(file) });
    registerModule(file, mod);
    return mod;
  }
  const source = readFileSync(file, 'utf8');
  const mod = new vm.SourceTextModule(source, {
    context,
    identifier: asFileUrl(file),
    initializeImportMeta(meta) {
      meta.url = asFileUrl(file);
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
function linkRegisteredModule(record) {
  if (!record) throw new Error('module dependency was not instantiated');
  if (record.mod.status !== 'unlinked' && record.mod.status !== 'linking') return Promise.resolve(record.mod);
  if (!record.linkPromise) {
    record.linkPromise = record.mod.link((specifier, referencingModule) =>
      dependencyFor(specifier, referencingModule, record),
    );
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
const documentScriptCounts = { inline: 0, external: 0 };
function runWithCurrentScript(script, source, filename) {
  const ownCurrentScript = Object.getOwnPropertyDescriptor(window.document, 'currentScript');
  Object.defineProperty(window.document, 'currentScript', {
    configurable: true,
    get: () => script,
  });
  try {
    return vm.runInContext(source, context, {
      filename,
      importModuleDynamically: async (spec) => loadDynamicHtmlModule(spec, filename),
    });
  } finally {
    if (ownCurrentScript) Object.defineProperty(window.document, 'currentScript', ownCurrentScript);
    else delete window.document.currentScript;
  }
}
function executeInlineScript(script) {
  if (executedScripts.has(script)) return;
  if (!executableClassicScript(script)) return;
  executedScripts.add(script);
  try {
    runWithCurrentScript(script, script.textContent ?? '', path.resolve(htmlPath));
    if (documentScriptsMode) documentScriptCounts.inline += 1;
  } catch (error) {
    const serialized = serializeError(error, { type: 'script-error' });
    errors.push(serialized);
    if (documentScriptsMode) documentScriptFailures.push({ ...serialized, type: 'inline-script-error' });
  }
}
function executeExternalClassicScript(script) {
  if (executedScripts.has(script) || !executableClassicScript(script)) return;
  executedScripts.add(script);
  const src = script.getAttribute('src') ?? '';
  let url = null;
  try { url = new URL(src, baseUrl); } catch { /* recorded below */ }
  if (!url || url.origin !== new URL(baseUrl).origin) {
    network.pending.push({ url: src, type: 'script', source: 'unavailable' });
    documentScriptFailures.push({ type: 'external-script-unavailable', src, reason: 'not-same-origin' });
    return;
  }
  const file = resolveLocal(src);
  if (!file) {
    network.pending.push({ url: url.href, type: 'script', source: 'unavailable' });
    documentScriptFailures.push({ type: 'external-script-unavailable', src, reason: 'no-local-artifact-file' });
    return;
  }
  try {
    network.answered.push({ url: url.href, type: 'script', source: 'local-file', file });
    runWithCurrentScript(script, readFileSync(file, 'utf8'), file);
    documentScriptCounts.external += 1;
  } catch (error) {
    const serialized = serializeError(error, { type: 'script-error', src });
    errors.push(serialized);
    documentScriptFailures.push({ ...serialized, type: 'external-script-error' });
  }
}
function executableClassicScript(script) {
  if (script.hasAttribute('nomodule')) return false;
  const type = (script.getAttribute('type') ?? '').split(';')[0].trim().toLowerCase();
  return !type || [
    'application/ecmascript',
    'application/javascript',
    'application/x-ecmascript',
    'application/x-javascript',
    'text/ecmascript',
    'text/javascript',
    'text/javascript1.0',
    'text/javascript1.1',
    'text/javascript1.2',
    'text/javascript1.3',
    'text/javascript1.4',
    'text/javascript1.5',
    'text/jscript',
    'text/livescript',
    'text/x-ecmascript',
    'text/x-javascript',
  ].includes(type);
}
function executeInitialClassicScripts() {
  for (const script of window.document.querySelectorAll('script')) {
    if (!executableClassicScript(script)) continue;
    if (script.hasAttribute('src')) {
      if (documentScriptsMode || shellClassicScriptsMode) executeExternalClassicScript(script);
    } else {
      executeInlineScript(script);
    }
  }
}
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

window.addEventListener('error', (event) => {
  event.preventDefault();
  recordUncaughtError('error', event.error ?? event.message);
});
window.addEventListener('unhandledrejection', (event) => {
  event.preventDefault();
  recordUncaughtError('unhandledrejection', event.reason);
});

const initialContentEmpty = new WeakMap();
for (const element of window.document.querySelectorAll('*')) {
  initialContentEmpty.set(element, element.children.length === 0 && (element.textContent ?? '').trim() === '');
}
const NON_MARKUP_BODY_TAGS = new Set(['script', 'style', 'template', 'link', 'meta', 'noscript']);
const initialMeaningfulChildren = new WeakMap();
const initialMeaningfulChildSet = new WeakSet();
for (const element of window.document.querySelectorAll('*')) {
  const children = [...element.childNodes].filter(
    (child) =>
      (child.nodeType === 1 && !NON_MARKUP_BODY_TAGS.has(child.localName))
      || (child.nodeType === 3 && (child.textContent ?? '').trim() !== ''),
  );
  initialMeaningfulChildren.set(element, children);
  for (const child of children) initialMeaningfulChildSet.add(child);
}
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
  removedElementCount: 0,
  attributeMutationCount: 0,
  characterDataMutationCount: 0,
  nonShellMutationCount: 0,
};
function mutationTargetIsShell(target) {
  const element = target?.nodeType === 1 ? target : target?.parentElement;
  return element ? shellElements.has(element) : false;
}
function countElements(node) {
  if (node?.nodeType !== 1) return 0;
  return 1 + node.querySelectorAll('*').length;
}
const documentScriptObserver = documentScriptsMode
  ? new window.MutationObserver((records) => {
      for (const record of records) {
        if (!mutationTargetIsShell(record.target)) documentScriptMutations.nonShellMutationCount += 1;
        if (record.type === 'attributes') {
          documentScriptMutations.attributeMutationCount += 1;
        } else if (record.type === 'characterData') {
          documentScriptMutations.characterDataMutationCount += 1;
        } else if (record.type === 'childList') {
          for (const node of record.addedNodes) documentScriptMutations.addedElementCount += countElements(node);
          for (const node of record.removedNodes) documentScriptMutations.removedElementCount += countElements(node);
        }
      }
    })
  : null;
if (documentScriptObserver) {
  documentScriptObserver.observe(window.document.documentElement, {
    childList: true,
    subtree: true,
    characterData: true,
    attributes: true,
  });
}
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
          parentInitiallyEmpty: parent ? initialContentEmpty.get(parent) === true : false,
          provenance: provenanceFor(node),
        });
      }
    }
  }
}
const mountObserver = new window.MutationObserver(recordMountMutations);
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
      const { node, parent, ...publicEntry } = entry;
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
        parentInitialMarkupReplaced,
        presentAtSettle: window.document.documentElement.contains(node),
      };
    }),
  };
}

let moduleError = null;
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
  // A bootstrap is explicit input, not a framework special case. Build tools that
  // emit hydration data can supply it here without changing the executor.
  if (bootstrapPath) {
    define('__browserlessState', state);
    window.eval(readFileSync(path.resolve(bootstrapPath), 'utf8'));
  }
  // Execute classic document scripts in document order. External same-origin files are
  // part of the explicit static-document contract; module graphs stay on the explicit loader.
  executeInitialClassicScripts();
  let entries = [];
  if (entryOverride) {
    entries = [{ src: entryOverride, inline: null, index: -1 }];
  } else {
    const scripts = [...window.document.querySelectorAll('script[type="module"]')];
    const hasClassicBootScript = [...window.document.querySelectorAll('script')].some((script) => executableClassicScript(script));
    if (!scripts.length && !documentScriptsMode && !hasClassicBootScript && !(shellClassicScriptsMode && documentScriptCounts.external > 0)) throw new Error('no module script entry in HTML');
    const scriptBase = window.document.baseURI || baseUrl;
    entries = scripts.map((script, index) => ({
      src: script.hasAttribute('src') ? new URL(script.getAttribute('src'), scriptBase).pathname : null,
      inline: script.hasAttribute('src') ? null : (script.textContent ?? ''),
      index,
    }));
  }
  mountObserver.observe(window.document.documentElement, { childList: true, subtree: true, characterData: true });
  for (const entry of entries) {
    let mod;
    if (entry.inline === null) {
      mod = instantiateModule(entry.src);
      await linkModule(mod);
    } else {
      const identifier = `${asFileUrl(path.resolve(htmlPath))}#inline-module-${entry.index}`;
      mod = new vm.SourceTextModule(entry.inline, {
        context,
        identifier,
        initializeImportMeta(meta) {
          meta.url = identifier;
          meta.resolve = (spec) => {
            const resolved = resolveSpecifier(spec, path.resolve(htmlPath));
            return /^[a-z]+:/.test(resolved) ? resolved : asWebUrl(resolved);
          };
        },
        importModuleDynamically: async (spec) => loadDynamicHtmlModule(spec, path.resolve(htmlPath)),
      });
      await linkInlineModule(mod, path.resolve(htmlPath));
    }
    await evaluateModule(mod);
  }
} catch (error) {
  moduleError = serializeError(error, { type: 'module-error' });
}

// React uses microtasks plus MessageChannel/macrotask scheduler work. Alternate a
// host task yield with virtual-timer draining. A continuous interval reaches the
// explicit callback bound instead of hanging the process.
let timerDrain = { fired: 0, remaining: 0, virtualNow: 0 };
let viewportScrollThrough = { scrolled: false, positions: 0, scrollHeight: 0 };
try {
  await new Promise((resolve) => setTimeout(resolve, 0));
  timerDrain = await drainVirtualTimers(512);
  await new Promise((resolve) => queueMicrotask(resolve));
  viewportScrollThrough = await scrollViewportThrough();
  for (let round = 0; round < 3; round += 1) {
    await new Promise((resolve) => setTimeout(resolve, 0));
    timerDrain = await drainVirtualTimers(512);
    await new Promise((resolve) => queueMicrotask(resolve));
  }
} catch (error) {
  recordUncaughtError('settle-error', error);
}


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
      const text = readFileSync(file, 'utf8');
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
    const position = lineColumnAt(readFileSync(file, 'utf8'), index);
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

documentScriptObserver?.disconnect();
const elements = serializeElements();
const stylesheets = collectStylesheets();
const images = elements
  .filter((element) => element.tag === 'img' && element.image)
  .map((element) => ({ xpath: element.xpath, ...element.image }));
const settledHash = window.location?.hash ?? '';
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
const observedRoutingMode = hashEvidenceCount > 0 ? 'hash' : (pathEvidenceCount > 0 ? 'path' : 'unresolved');
const fatalError = moduleError ?? uncaughtErrors[0] ?? null;
const failureCode = moduleError
  ? 'execution-module-error'
  : (uncaughtErrors.length > 0 ? 'execution-runtime-error' : null);
const result = {
  input: { html: path.resolve(htmlPath), root, projectRoot, baseUrl, isSecureContext: secureContext, width, height, fixedNow, seed, measurementRound: layoutMeasurements.round },
  settledUrl: window.location?.href ?? baseUrl,
  location: {
    href: window.location.href,
    pathname: window.location.pathname,
    search: window.location.search,
    hash: settledHash,
  },
  routing: {
    observedMode: observedRoutingMode,
    hashchangeListeners: routingEvidence.hashchangeListeners + (onhashchangeAssigned ? 1 : 0),
    popstateListeners: routingEvidence.popstateListeners + (onpopstateAssigned ? 1 : 0),
    hashHistoryCalls: routingEvidence.hashHistoryCalls,
    pathHistoryCalls: routingEvidence.pathHistoryCalls,
    hashRouteChanged,
  },
  settled: fatalError === null,
  failure: fatalError
    ? {
        code: failureCode,
        error: fatalError,
        missingBrowserApis,
        partialElementCount: elements.length,
      }
    : null,
  moduleError,
  uncaughtErrors,
  errors,
  missingBrowserApis,
  network,
  clipboard,
  debugY: window.__debugY,
  modules: [...moduleCache.keys()],
  probe: probeOutput(),
  mount: mountEvidence(),
  location: {
    href: window.location.href,
    pathname: window.location.pathname,
    search: window.location.search,
    hash: settledHash,
  },
  routing: {
    observedMode: observedRoutingMode,
    hashchangeListeners: routingEvidence.hashchangeListeners + (onhashchangeAssigned ? 1 : 0),
    popstateListeners: routingEvidence.popstateListeners + (onpopstateAssigned ? 1 : 0),
    hashHistoryCalls: routingEvidence.hashHistoryCalls,
    pathHistoryCalls: routingEvidence.pathHistoryCalls,
    hashRouteChanged,
  },
  storageReads: runtimeStorageReads,
  html: window.document.documentElement.outerHTML,
  elements,
  images,
  tree: serializeDocumentTree(),
  stylesheets,
  measurementReads: {
    round: layoutMeasurements.round,
    count: measurementReadCount,
    truncated: measurementReadsTruncated,
    reads: measurementReads,
  },
  timerDrain,
  settle: { quietMs: SETTLE_QUIET_MS, virtualTime: settleTime, pendingTimers: virtualTimers.size },
  viewportScrollThrough,
  shellScripts: shellClassicScriptsMode
    ? {
        ordering: 'document-order',
        externalExecuted: documentScriptCounts.external,
        failures: documentScriptFailures,
      }
    : undefined,
  documentScripts: documentScriptsMode
    ? {
        ...documentScriptMutations,
        executedInlineScriptCount: documentScriptCounts.inline,
        executedExternalScriptCount: documentScriptCounts.external,
        failures: documentScriptFailures,
      }
    : undefined,
  metrics: {
    wallMs: Math.round((performance.now() - started) * 100) / 100,
    rssBytes: process.memoryUsage().rss,
    maxRssBytes: process.resourceUsage().maxRSS * 1024,
    elementCount: elements.length,
  },
};
mkdirSync(path.dirname(out), { recursive: true });
writeFileSync(out, `${JSON.stringify(result, null, 2)}\n`);
window.close();
console.log(JSON.stringify({ out, settled: result.settled, elements: elements.length, wallMs: result.metrics.wallMs, maxRssBytes: result.metrics.maxRssBytes, moduleError: moduleError?.message, pendingNetwork: network.pending.length }));
