#!/usr/bin/env node
// Experimental browserless execution spike. Generic: project-specific bootstrap data is an explicit input.
import { JSDOM } from 'jsdom';
import vm from 'node:vm';
import { readFileSync, writeFileSync, mkdirSync, existsSync } from 'node:fs';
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
if (!htmlPath) {
  console.error('usage: execute-browserless.mjs --html index.html --root DIR [--module assets/x.js] [--state-json state.json] [--bootstrap-js bootstrap.js] --out dom.json');
  process.exit(2);
}
const started = performance.now();
const html = readFileSync(htmlPath, 'utf8');
const state = statePath ? JSON.parse(readFileSync(statePath, 'utf8')) : {};

const dom = new JSDOM(html, {
  url: baseUrl,
  runScripts: 'outside-only',
  pretendToBeVisual: true,
  resources: undefined,
});
const { window } = dom;
const context = dom.getInternalVMContext();
const missingBrowserApis = [];
const network = { answered: [], pending: [], failed: [] };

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
function seededRandom() {
  randomState = (randomState + 0x6D2B79F5) >>> 0;
  let z = randomState;
  z = Math.imul(z ^ (z >>> 15), z | 1);
  z ^= z + Math.imul(z ^ (z >>> 7), z | 61);
  return ((z ^ (z >>> 14)) >>> 0) / 4294967296;
}
const deterministicMath = Object.create(Math);
deterministicMath.random = seededRandom;
define('Math', deterministicMath);

// Virtual timers inside the application context. The host event loop stays real;
// application-visible callbacks are queued and drained in increasing virtual time.
let nextTimerId = 1;
let virtualNow = 0;
const virtualTimers = new Map();
function scheduleVirtual(callback, delay, args, repeat) {
  if (typeof callback !== 'function') return 0;
  const id = nextTimerId++;
  const ms = Math.max(0, Number(delay) || 0);
  virtualTimers.set(id, { callback, args, time: virtualNow + ms, repeat, interval: ms });
  return id;
}
define('setTimeout', (callback, delay, ...args) => scheduleVirtual(callback, delay, args, false));
define('setInterval', (callback, delay, ...args) => scheduleVirtual(callback, delay, args, true));
define('clearTimeout', (id) => virtualTimers.delete(id));
define('clearInterval', (id) => virtualTimers.delete(id));
define('requestAnimationFrame', (callback) => scheduleVirtual(callback, 16, [virtualNow], false));
define('cancelAnimationFrame', (id) => virtualTimers.delete(id));
async function drainVirtualTimers(maxCallbacks = 512) {
  let fired = 0;
  while (virtualTimers.size && fired < maxCallbacks) {
    let chosen = null;
    for (const [id, timer] of virtualTimers) {
      if (!chosen || timer.time < chosen.timer.time || (timer.time === chosen.timer.time && id < chosen.id)) chosen = { id, timer };
    }
    if (!chosen) break;
    virtualTimers.delete(chosen.id);
    virtualNow = Math.max(virtualNow, chosen.timer.time);
    if (chosen.timer.repeat) {
      chosen.timer.time = virtualNow + chosen.timer.interval;
      virtualTimers.set(chosen.id, chosen.timer);
    }
    fired += 1;
    try { chosen.timer.callback(...chosen.timer.args); } catch (error) {
      errors.push({ type: 'timer-error', message: error instanceof Error ? error.message : String(error) });
    }
    await new Promise((resolve) => queueMicrotask(resolve));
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
  "crypto",
  "performance",
]) {
  if (typeof window[name] === "undefined" && typeof globalThis[name] !== "undefined") define(name, globalThis[name]);
}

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
class NeverObserver {
  constructor(callback) { this.callback = callback; }
  observe() {}
  unobserve() {}
  disconnect() {}
  takeRecords() { return []; }
}
if (!window.ResizeObserver) define('ResizeObserver', NeverObserver);
if (!window.IntersectionObserver) define('IntersectionObserver', NeverObserver);
if (!window.MutationObserver) missingBrowserApis.push('MutationObserver');
// jsdom has no raster canvas. The execution spike needs the DOM tree, not pixels;
// a bounded no-op context lets canvas libraries finish their initial commit without
// pretending that any pixel or measurement evidence exists.
function canvasContextStub(canvas) {
  const base = {
    canvas,
    measureText: () => ({ width: 0 }),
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
define('scrollTo', () => {});
if (!window.getComputedStyle) missingBrowserApis.push('getComputedStyle');

function storageValues() {
  return state.environment?.storage ?? state.storage ?? {};
}
for (const [key, value] of Object.entries(storageValues())) {
  window.localStorage.setItem(key, String(value));
}
if (typeof state.environment?.navigatorOnLine === "boolean") {
  Object.defineProperty(window.navigator, "onLine", { value: state.environment.navigatorOnLine, configurable: true });
}
if (state.environment?.language) {
  Object.defineProperty(window.navigator, 'language', { value: state.environment.language, configurable: true });
  Object.defineProperty(window.navigator, 'languages', { value: [state.environment.language], configurable: true });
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
  try { url = new URL(urlText, baseUrl); } catch { return null; }
  if (url.protocol === "file:") {
    try {
      const direct = fileURLToPath(url);
      if (path.normalize(direct).startsWith(root) && existsSync(direct)) return direct;
    } catch { return null; }
    return null;
  }
  if (url.origin !== new URL(baseUrl).origin) return null;
  let pathname;
  try { pathname = decodeURIComponent(url.pathname); } catch { return null; }
  const candidates = [];
  // Static archives often use ./archive relative to the document. URL resolution has
  // already normalized that to /archive when the document is at the root.
  candidates.push(path.join(root, pathname));
  candidates.push(path.join(root, pathname.replace(/^\/+/, '')));
  candidates.push(path.join(root, 'dist', pathname.replace(/^\/+/, '')));
  for (const candidate of candidates) {
    const normalized = path.normalize(candidate);
    if (!normalized.startsWith(root)) continue;
    if (existsSync(normalized) && !normalized.endsWith(path.sep)) return normalized;
  }
  return null;
}
function responseFor(file) {
  const bytes = readFileSync(file);
  return {
    ok: true,
    status: 200,
    headers: new window.Headers({ 'content-type': contentType(file) }),
    url: pathToFileURL(file).href,
    arrayBuffer: async () => bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength),
    text: async () => bytes.toString('utf8'),
    json: async () => JSON.parse(bytes.toString('utf8')),
    clone() { return responseFor(file); },
  };
}
function answerDeclaredResource(urlText) {
  const resources = state.environment?.resources ?? state.resources ?? {};
  const exact = resources[urlText];
  if (exact === 'failed') return { failed: true };
  if (exact === 'unknown') return { unknown: true };
  if (exact && typeof exact === 'object' && 'body' in exact) {
    return {
      response: {
        ok: true,
        status: 200,
        headers: new window.Headers({ 'content-type': exact.contentType ?? 'application/json' }),
        url: urlText,
        text: async () => typeof exact.body === 'string' ? exact.body : JSON.stringify(exact.body),
        json: async () => typeof exact.body === 'string' ? JSON.parse(exact.body) : exact.body,
        arrayBuffer: async () => new TextEncoder().encode(typeof exact.body === 'string' ? exact.body : JSON.stringify(exact.body)).buffer,
        clone() { return this; },
      },
    };
  }
  return {};
}
async function controlledFetch(input, init = {}) {
  const urlText = typeof input === 'string' ? input : input?.url ?? String(input);
  const declared = answerDeclaredResource(new URL(urlText, baseUrl).href) ;
  const local = resolveLocal(urlText);
  if (declared.response) {
    network.answered.push({ url: urlText, source: 'declared' });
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
  network.pending.push({ url: urlText, init: { method: init.method ?? 'GET' } });
  return new Promise(() => {});
}
define('fetch', controlledFetch);
if (typeof window.Request === 'undefined') define('Request', class Request { constructor(url, init = {}) { this.url = String(url); Object.assign(this, init); } });
if (typeof window.XMLHttpRequest !== 'undefined') {
  // Keep the constructor visible, but make network use explicit and pending-by-default.
  const Xhr = window.XMLHttpRequest;
  class ControlledXHR extends Xhr {
    open(method, url) {
      this.__duiUrl = String(url);
      network.pending.push({ url: this.__duiUrl, type: 'XMLHttpRequest', method });
    }
    send() { /* Unknown resources stay pending. */ }
  }
  define('XMLHttpRequest', ControlledXHR);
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
      depth,
    });
    for (const child of element.children) visit(child, depth + 1);
  };
  for (const child of window.document.documentElement.children) visit(child, 0);
  return result;
}

function serializeNode(node) {
  if (node.nodeType === 3) {
    return { kind: 'text', value: node.nodeValue ?? '' };
  }
  if (node.nodeType !== 1) return null;
  const attrs = {};
  for (const attr of node.attributes) attrs[attr.name] = attr.value;
  return {
    kind: 'element',
    tag: node.localName,
    attributes: attrs,
    children: [...node.childNodes].map(serializeNode).filter(Boolean),
  };
}
function serializeDocumentTree() {
  return serializeNode(window.document.documentElement);
}

const moduleCache = new Map();
function asFileUrl(file) {
  return pathToFileURL(file).href;
}
function resolveSpecifier(specifier, referrerFile) {
  if (/^(node:|https?:|data:|blob:)/.test(specifier)) return specifier;
  if (specifier.startsWith('/')) return path.join(root, specifier);
  const base = referrerFile ? path.dirname(referrerFile) : root;
  return path.resolve(base, specifier);
}
async function instantiateModule(specifier, referrerFile = null) {
  const resolved = resolveSpecifier(specifier, referrerFile);
  if (/^(node:|https?:|data:|blob:)/.test(resolved)) throw new Error(`unsupported external module ${resolved}`);
  const file = path.normalize(resolved);
  if (moduleCache.has(file)) return moduleCache.get(file);
  if (!existsSync(file)) throw new Error(`module not found: ${file} (from ${referrerFile ?? 'entry'})`);
  if (/\.css($|\?)/.test(file)) {
    const mod = new vm.SourceTextModule('export default {};', { context, identifier: asFileUrl(file) });
    moduleCache.set(file, mod);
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
        return /^[a-z]+:/.test(r) ? r : asFileUrl(r);
      };
    },
    importModuleDynamically: async (spec, _referencingModule) => {
      const dynamic = await instantiateModule(spec, file);
      // Node's vm implementation exposes instantiated-but-not-yet-evaluated hoisted
      // exports if the callback only links the module. Evaluate explicitly; repeated
      // evaluation is a no-op and circular graphs are owned by the vm.
      if (dynamic.status === "linked") await dynamic.evaluate();
      return dynamic;
    },
  });
  moduleCache.set(file, mod);
  await mod.link(async (spec) => instantiateModule(spec, file));
  return mod;
}

const executedScripts = new WeakSet();
function executeInlineScript(script) {
  if (executedScripts.has(script)) return;
  const type = (script.getAttribute('type') ?? '').trim().toLowerCase();
  if (type && !['text/javascript', 'javascript'].includes(type)) return;
  executedScripts.add(script);
  try {
    window.eval(script.textContent ?? '');
  } catch (error) {
    errors.push({ type: 'script-error', message: error instanceof Error ? error.message : String(error) });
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
    if (script.src) network.pending.push({ url: script.src, type: 'script' });
    else executeInlineScript(script);
  }
});
scriptObserver.observe(window.document, { childList: true, subtree: true });

const errors = [];
window.addEventListener('error', (event) => errors.push({ type: 'error', message: event.message }));
window.addEventListener('unhandledrejection', (event) => errors.push({ type: 'unhandledrejection', message: String(event.reason) }));

let moduleError = null;
try {
  // A bootstrap is explicit input, not a framework special case. Build tools that
  // emit hydration data can supply it here without changing the executor.
  if (bootstrapPath) {
    define('__browserlessState', state);
    window.eval(readFileSync(path.resolve(bootstrapPath), 'utf8'));
  }
  // Execute inline non-module scripts from the host HTML. Module scripts are handled
  // by the explicit loader because jsdom does not implement browser ESM loading.
  for (const script of window.document.querySelectorAll('script:not([src])')) {
    const type = script.getAttribute('type');
    if (!type || type === 'text/javascript') executeInlineScript(script);
  }
  let entry = entryOverride;
  if (!entry) {
    const script = window.document.querySelector('script[type="module"][src]');
    if (!script) throw new Error('no module script entry in HTML');
    entry = new URL(script.getAttribute('src'), baseUrl).pathname;
  }
  const mod = await instantiateModule(entry);
  await mod.evaluate();
} catch (error) {
  moduleError = error instanceof Error ? { message: error.message, stack: error.stack } : { message: String(error) };
}

// React uses microtasks plus MessageChannel/macrotask scheduler work. Alternate a
// host task yield with virtual-timer draining. A continuous interval reaches the
// explicit callback bound instead of hanging the process.
let timerDrain = { fired: 0, remaining: 0, virtualNow: 0 };
for (let round = 0; round < 4; round += 1) {
  await new Promise((resolve) => setTimeout(resolve, 0));
  timerDrain = await drainVirtualTimers(512);
  await new Promise((resolve) => queueMicrotask(resolve));
}

const elements = serializeElements();
const result = {
  input: { html: path.resolve(htmlPath), root, baseUrl, width, height, fixedNow, seed },
  settled: moduleError === null,
  moduleError,
  errors,
  missingBrowserApis,
  network,
  debugY: window.__debugY,
  modules: [...moduleCache.keys()],
  html: window.document.documentElement.outerHTML,
  elements,
  tree: serializeDocumentTree(),
  timerDrain,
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
