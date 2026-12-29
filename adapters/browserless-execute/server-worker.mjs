#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';
import { Readable, Writable } from 'node:stream';
import { AsyncLocalStorage } from 'node:async_hooks';
import { fileURLToPath, pathToFileURL } from 'node:url';
import Module, { createRequire, registerHooks } from 'node:module';
import vm from 'node:vm';
import { applicationStack } from './application-stack.mjs';
import { wallClockNow } from './host/wall-clock.mts';
import { createMemoryCheckpoint } from './memory-checkpoint.mts';
import { rules as memoryRules } from './server-rules.mts';
import { trackHostWork } from './server-host-work.mts';
import { fixServerInputs } from './server-inputs.mts';
import { endlessTimers, entryIsIdle, stopServerTimers } from './server-timers.mts';
import { setFlagsFromString } from 'node:v8';

function opt(name) {
  const i = process.argv.indexOf(name);
  return i >= 0 ? process.argv[i + 1] : undefined;
}
const root = path.resolve(opt('--root') ?? '');
const entry = path.resolve(opt('--entry') ?? '');
const requestUrlText = opt('--url') ?? '/';
const statePath = opt('--state-json');
const out = path.resolve(opt('--out') ?? 'server-render.json');
const heapCapBytes = Number(opt('--heap-cap-bytes') ?? 0);
if (!root || !entry || !statePath) {
  console.error('usage: server-worker.mjs --root DIR --entry FILE --url PATH --state-json state.json --out render.json');
  process.exit(2);
}
const tempRoot = path.dirname(out);
const state = JSON.parse(fs.readFileSync(statePath, 'utf8'));
const started = wallClockNow();
const diagnostics = {
  unresolvedInputs: [],
  blocked: [],
  filesystemDenied: [],
  network: { answered: [], failed: [], pending: [] },
  appliedInputs: [],
};
const originalFs = {
  readFileSync: fs.readFileSync,
  readdirSync: fs.readdirSync,
  statSync: fs.statSync,
  lstatSync: fs.lstatSync,
  realpathSync: fs.realpathSync,
  existsSync: fs.existsSync,
  createReadStream: fs.createReadStream,
  createWriteStream: fs.createWriteStream,
  openSync: fs.openSync,
  writeFileSync: fs.writeFileSync,
  mkdirSync: fs.mkdirSync,
};

// The server handler runs in this worker's main context, which never receives the temporary
// GC global. Capture the hook in a host-only context before turning the V8 flag back off.
setFlagsFromString('--expose-gc');
const gcHookContext = vm.createContext({});
const collectGarbageNow = vm.runInContext('gc', gcHookContext);
setFlagsFromString('--no-expose-gc');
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
  const report = {
    status: 0,
    headers: {},
    html: '',
    diagnostics,
    error: {
      message: `heap+external ${entry.measuredBytes} bytes exceeds ${entry.capBytes} bytes at checkpoint ${entry.checkpoint}`,
      code: 'memory-cap-exceeded',
      measuredBytes: entry.measuredBytes,
      capBytes: entry.capBytes,
      checkpoint: entry.checkpoint,
    },
    memory: memoryEvidence(),
    metrics: {
      wallMs: Math.round(wallClockNow() - started),
      rssBytes: process.memoryUsage().rss,
    },
  };
  originalFs.mkdirSync(path.dirname(out), { recursive: true });
  originalFs.writeFileSync(out, `${JSON.stringify(report)}\n`);
  process.exit(0);
}
const memoryCheckpoint = createMemoryCheckpoint(
  memoryRules,
  heapCapBytes, collectGarbageNow, () => new Promise((resolve) => setImmediate(resolve)),
  memoryCheckpoints, writeMemoryCapFailure,
);
const readRoots = (Array.isArray(state.serverReadRoots) ? state.serverReadRoots : [root])
  .map((value) => path.resolve(String(value)))
  .map((value) => {
    try { return originalFs.realpathSync(value); } catch { return value; }
  });
const tempReal = (() => {
  try { return originalFs.realpathSync(tempRoot); } catch { return tempRoot; }
})();
function canonical(file) {
  if (file instanceof URL) {
    try { file = fileURLToPath(file); } catch { return String(file); }
  }
  const text = Buffer.isBuffer(file) ? file.toString() : String(file ?? '');
  if (!text || text.includes('\0')) return '';
  const resolved = path.resolve(text);
  try { return originalFs.realpathSync(resolved); } catch { return resolved; }
}
function inside(file, base) {
  return file === base || file.startsWith(base + path.sep);
}
function readAllowed(file) {
  const real = canonical(file);
  return Boolean(real) && readRoots.some((base) => inside(real, base));
}
function writeAllowed(file) {
  const real = canonical(file);
  return Boolean(real) && inside(real, tempReal);
}
function denyFs(file, operation, access) {
  if (diagnostics.filesystemDenied.length < 64) {
    diagnostics.filesystemDenied.push({ operation, access, path: String(file) });
  }
  const error = new Error(`server-render filesystem ${access} is outside the confined roots: ${operation}`);
  error.code = 'ERR_DUI_CONFINED_FS';
  return error;
}
function pathArgument(args) {
  const first = args[0];
  return typeof first === 'string' || Buffer.isBuffer(first) || first instanceof URL ? first : null;
}
function wrapRead(name) {
  const original = fs[name];
  if (typeof original !== 'function') return;
  fs[name] = function confinedRead(...args) {
    const file = pathArgument(args);
    if (file && !readAllowed(file)) throw denyFs(file, name, 'read');
    return original.apply(this, args);
  };
}
function wrapWrite(name) {
  const original = fs[name];
  if (typeof original !== 'function') return;
  fs[name] = function confinedWrite(...args) {
    const file = pathArgument(args);
    if (file && !writeAllowed(file)) throw denyFs(file, name, 'write');
    return original.apply(this, args);
  };
}
for (const name of ['readFileSync', 'readdirSync', 'statSync', 'lstatSync', 'realpathSync', 'createReadStream', 'accessSync', 'opendirSync']) wrapRead(name);
for (const name of ['writeFileSync', 'appendFileSync', 'mkdirSync', 'rmSync', 'renameSync', 'copyFileSync', 'cpSync', 'unlinkSync', 'symlinkSync', 'linkSync', 'chmodSync', 'chownSync', 'utimesSync', 'truncateSync', 'createWriteStream']) wrapWrite(name);
const originalOpenSync = fs.openSync;
fs.openSync = function confinedOpen(file, flags, ...rest) {
  const write = /[wax+]/.test(String(flags)) || typeof flags === 'number' && (flags & 1 || flags & 2);
  if (write ? !writeAllowed(file) : !readAllowed(file)) throw denyFs(file, 'openSync', write ? 'write' : 'read');
  return originalOpenSync.call(this, file, flags, ...rest);
};
const originalExists = fs.existsSync;
fs.existsSync = function confinedExists(file) {
  if (!readAllowed(file) && !writeAllowed(file)) return false;
  return originalExists.call(this, file);
};
if (fs.promises) {
  for (const [name, access] of Object.entries({ readFile: 'read', readdir: 'read', stat: 'read', lstat: 'read', realpath: 'read', access: 'read', open: 'read', writeFile: 'write', appendFile: 'write', mkdir: 'write', rm: 'write', rename: 'write', copyFile: 'write', cp: 'write', unlink: 'write', symlink: 'write', link: 'write', chmod: 'write', chown: 'write', utimes: 'write', truncate: 'write' })) {
    const original = fs.promises[name];
    if (typeof original !== 'function') continue;
    fs.promises[name] = async function confinedPromise(...args) {
      const file = pathArgument(args);
      if (file && !(access === 'read' ? readAllowed(file) : writeAllowed(file))) throw denyFs(file, `promises.${name}`, access);
      return trackHostWork(original.apply(this, args));
    };
  }
}
const originalLoad = Module._load;
const blockedModules = new Set(['net', 'node:net', 'tls', 'node:tls', 'http', 'node:http', 'https', 'node:https', 'http2', 'node:http2', 'dns', 'node:dns', 'dns/promises', 'node:dns/promises', 'child_process', 'node:child_process', 'worker_threads', 'node:worker_threads', 'dgram', 'node:dgram']);
Module._load = function confinedModuleLoad(request, parent, isMain) {
  if (blockedModules.has(request)) {
    if (diagnostics.blocked.length < 64) diagnostics.blocked.push({ type: 'builtin', name: request });
    const error = new Error(`server-render builtin is unavailable in the confined worker: ${request}`);
    error.code = 'ERR_DUI_BLOCKED_BUILTIN';
    throw error;
  }
  return originalLoad.call(this, request, parent, isMain);
};
function blockedBuiltinError(request) {
  if (diagnostics.blocked.length < 64) diagnostics.blocked.push({ type: 'builtin', name: request });
  const error = new Error(`server-render builtin is unavailable in the confined worker: ${request}`);
  error.code = 'ERR_DUI_BLOCKED_BUILTIN';
  return error;
}
registerHooks({
  resolve(specifier, context, nextResolve) {
    const name = specifier.startsWith('node:') ? specifier : `node:${specifier}`;
    if (blockedModules.has(specifier) || blockedModules.has(name)) throw blockedBuiltinError(specifier);
    return nextResolve(specifier, context);
  },
});
const originalGetBuiltinModule = process.getBuiltinModule?.bind(process);
if (originalGetBuiltinModule) {
  process.getBuiltinModule = function confinedGetBuiltinModule(request) {
    const name = String(request).startsWith('node:') ? String(request) : `node:${request}`;
    if (blockedModules.has(String(request)) || blockedModules.has(name)) throw blockedBuiltinError(String(request));
    return originalGetBuiltinModule(request);
  };
}
if (typeof globalThis.WebSocket === 'function') {
  const ConfinedWebSocket = class {
    constructor() {
      if (diagnostics.blocked.length < 64) diagnostics.blocked.push({ type: 'network', name: 'WebSocket' });
      const error = new Error('server-render network access is unavailable in the confined worker: WebSocket');
      error.code = 'ERR_DUI_BLOCKED_NETWORK';
      throw error;
    }
  };
  Object.defineProperty(globalThis, 'WebSocket', {
    configurable: false,
    enumerable: false,
    writable: false,
    value: ConfinedWebSocket,
  });
}
function resourceEntry(urlText, base) {
  const resources = state.environment?.resources ?? state.resources ?? {};
  let absolute;
  let pathname = null;
  try {
    absolute = new URL(urlText, base).href;
    pathname = new URL(absolute).pathname;
  } catch {
    absolute = String(urlText);
  }
  for (const key of [absolute, pathname, String(urlText)]) {
    if (key && Object.prototype.hasOwnProperty.call(resources, key)) return resources[key];
  }
  return undefined;
}
globalThis.fetch = async function confinedFetch(input, init = {}) {
  const urlText = typeof input === 'string' ? input : input?.url ?? String(input);
  const exact = resourceEntry(urlText, 'https://dui.local/');
  if (exact && typeof exact === 'object' && 'body' in exact) {
    diagnostics.network.answered.push({ url: urlText, source: 'declared' });
    const body = typeof exact.body === 'string' ? exact.body : JSON.stringify(exact.body);
    return new Response(body, { status: 200, headers: { 'content-type': exact.contentType ?? 'application/json' } });
  }
  if (exact === 'failed') {
    diagnostics.network.failed.push({ url: urlText, source: 'declared' });
    throw new TypeError('fetch failed (declared resource failure)');
  }
  diagnostics.unresolvedInputs.push({ type: 'server-fetch', url: urlText, reason: 'no declared server resource answer' });
  diagnostics.network.pending.push({ url: urlText, init: { method: init?.method ?? input?.method ?? 'GET' } });
  throw new TypeError('server-render fetch input is undeclared');
};
if (typeof globalThis.AsyncLocalStorage !== 'function') globalThis.AsyncLocalStorage = AsyncLocalStorage;
let runtimeRouteMatcher;
function officialRouteMatch(pathname) {
  const matcher = runtimeRouteMatcher ?? state.serverRouteMatcher ?? state.server?.routeMatcher;
  if (!matcher || typeof matcher.regex !== 'string') {
    return { missing: true, reason: 'no official built route matcher was recorded for the emitted server entry' };
  }
  let regex;
  try {
    regex = new RegExp(matcher.namedRegex ?? matcher.regex, matcher.flags ?? '');
  } catch (error) {
    return { missing: true, reason: `official built route matcher could not be applied: ${error instanceof Error ? error.message : String(error)}` };
  }
  return { matches: regex.test(pathname), route: matcher.page ?? state.serverRoute ?? state.server?.route };
}
class MemoryRequest extends Readable {
  constructor(url, method, headers) {
    super();
    this.url = url;
    this.method = method;
    this.headers = headers;
    this.httpVersion = '1.1';
    this.httpVersionMajor = 1;
    this.httpVersionMinor = 1;
    this.socket = { encrypted: true, remoteAddress: undefined };
    this.connection = this.socket;
  }
  get headersDistinct() {
    const out = {};
    for (const [key, value] of Object.entries(this.headers)) out[key] = Array.isArray(value) ? value : [String(value)];
    return out;
  }
  _read() {
    this.push(null);
  }
}
class MemoryResponse extends Writable {
  constructor() {
    super();
    this.statusCode = 200;
    this.statusMessage = '';
    this.headers = new Map();
    this.buffers = [];
    this.headersSent = false;
    this.socket = null;
    this.connection = null;
  }
  _write(chunk, _encoding, callback) {
    this.buffers.push(Buffer.isBuffer(chunk) ? chunk : Buffer.from(chunk));
    callback();
  }
  end(chunk, ...rest) {
    if (typeof chunk === 'string' || Buffer.isBuffer(chunk)) return super.end(chunk, ...rest);
    return super.end(...rest);
  }
  setHeader(name, value) { this.headers.set(String(name).toLowerCase(), value); return this; }
  getHeader(name) { return this.headers.get(String(name).toLowerCase()); }
  getHeaders() { return Object.fromEntries(this.headers); }
  getHeaderNames() { return [...this.headers.keys()]; }
  hasHeader(name) { return this.headers.has(String(name).toLowerCase()); }
  removeHeader(name) { this.headers.delete(String(name).toLowerCase()); }
  appendHeader(name, value) {
    const key = String(name).toLowerCase();
    const prior = this.headers.get(key);
    this.headers.set(key, prior === undefined ? value : [...(Array.isArray(prior) ? prior : [prior]), value]);
    return this;
  }
  writeHead(status, message, headers) {
    this.statusCode = status;
    if (typeof message === 'string') this.statusMessage = message;
    const object = typeof message === 'object' && message !== null ? message : headers;
    if (object) for (const [name, value] of Object.entries(object)) this.setHeader(name, value);
    this.headersSent = true;
    return this;
  }
  flushHeaders() { this.headersSent = true; }
  _implicitHeader() {}
}
function headerInput() {
  const request = state.request ?? state.serverRequest ?? {};
  const headers = {};
  for (const [name, value] of Object.entries(request.headers ?? {})) {
    if (value !== undefined && value !== null) headers[String(name).toLowerCase()] = Array.isArray(value) ? value.join(', ') : String(value);
  }
  headers.host ??= 'dui.local';
  headers['user-agent'] ??= 'dui-browserless/1';
  headers.accept ??= 'text/html,application/xhtml+xml';
  headers['x-forwarded-proto'] ??= 'https';
  const cookies = Object.entries(request.cookies ?? {}).map(([name, value]) => `${encodeURIComponent(name)}=${encodeURIComponent(String(value))}`);
  if (cookies.length) {
    headers.cookie = headers.cookie ? `${headers.cookie}; ${cookies.join('; ')}` : cookies.join('; ');
  }
  for (const key of ['headers', 'cookies', 'searchParams']) {
    if (request[key] && Object.keys(request[key]).length) diagnostics.appliedInputs.push({ type: key, provenance: request.provenance?.[key] ?? state.requestProvenance?.[key] ?? 'declared' });
  }
  return { request, headers };
}
function preparedRequest() {
  const { request, headers } = headerInput();
  const base = 'https://dui.local';
  const url = new URL(requestUrlText, base);
  for (const [name, value] of Object.entries(request.searchParams ?? {})) {
    url.searchParams.delete(name);
    for (const item of Array.isArray(value) ? value : [value]) if (item !== null && item !== undefined) url.searchParams.append(name, String(item));
  }
  const routePattern = state.serverRoute ?? state.server?.route;
  const officialMatch = officialRouteMatch(url.pathname);
  if (!officialMatch.matches) {
    const reason = officialMatch.reason ?? 'request URL does not match the official built route matcher for the emitted server entry';
    diagnostics.unresolvedInputs.push({ type: officialMatch.missing ? 'route-matcher-missing' : 'route-mismatch', route: officialMatch.route ?? routePattern, pathname: url.pathname, reason });
    return { mismatch: true, result: { status: 0, headers: {}, html: '', diagnostics, metrics: { wallMs: Math.round(wallClockNow() - started) } } };
  }
  return { request, headers, url, target: `${url.pathname}${url.search}` };
}
/**
 * Waits for the end of a response that its handler left open. One that never ends, because nothing
 * is left to continue it or because timers repeat without end, is told and keeps what it wrote.
 */
async function responseEnd(response) {
  if (response.writableEnded) return;
  const ended = new Promise((resolve) => { response.once('finish', resolve); });
  await Promise.race([ended, entryIsIdle(() => response.writableEnded), endlessTimers]);
  // A browser also shows what such a response has sent, so this is no missing input.
  if (!response.writableEnded) diagnostics.unfinishedResponse = true;
}
async function renderNodeStyle(handler) {
  const prepared = preparedRequest();
  if (prepared.mismatch) return prepared.result;
  const { request, headers, target } = prepared;
  const req = new MemoryRequest(target, String(request.method ?? 'GET').toUpperCase(), headers);
  const res = new MemoryResponse();
  const pending = [];
  const ctx = { waitUntil(promise) { pending.push(Promise.resolve(promise)); } };
  await beforeEndlessTimers(handler(req, res, ctx));
  await responseEnd(res);
  if (res.writableEnded) await beforeEndlessTimers(Promise.allSettled(pending));
  const html = Buffer.concat(res.buffers).toString('utf8');
  return { status: res.statusCode ?? 0, headers: res.getHeaders(), html, diagnostics, metrics: { wallMs: Math.round(wallClockNow() - started), rssBytes: process.memoryUsage().rss } };
}
function serverAsset(file) {
  const clean = String(file ?? '').replace(/^\/+/, '');
  if (!clean || clean.includes('\0') || clean.split('/').includes('..')) return null;
  const entryDir = path.dirname(entry);
  const declaredRoots = Array.isArray(state.serverContract?.assetRoots) ? state.serverContract.assetRoots : [''];
  const candidates = [];
  for (const base of declaredRoots) {
    const cleanBase = String(base ?? '').replace(/^\/+|\/+$/g, '');
    candidates.push(path.join(root, cleanBase, clean));
  }
  candidates.push(path.join(entryDir, clean));
  for (const candidate of candidates) {
    if (readAllowed(candidate) && originalFs.existsSync(candidate)) return originalFs.createReadStream(candidate);
  }
  return null;
}
function contractPath(file) {
  const base = path.resolve(String(state.serverWorkingDirectory || root));
  return path.resolve(base, String(file ?? ''));
}
async function importContractModule(file) {
  const resolved = contractPath(file);
  if (!resolved || !originalFs.existsSync(resolved) || !readAllowed(resolved)) {
    throw new Error(`declared server module is unavailable inside the confined read roots: ${file}`);
  }
  return import(pathToFileURL(resolved).href);
}
function exportedValue(module, name) {
  if (!name || name === 'default') return module?.default ?? module;
  let value = module;
  for (const part of String(name).split('.')) value = value?.[part];
  return value;
}
function matcherJson(value, depth = 0) {
  if (value === null || typeof value === 'string' || typeof value === 'number' || typeof value === 'boolean') return value;
  if (!value || typeof value !== 'object' || depth > 16) return undefined;
  if (Array.isArray(value)) return value.map((item) => matcherJson(item, depth + 1)).filter((item) => item !== undefined);
  const out = {};
  for (const [key, item] of Object.entries(value)) {
    const converted = matcherJson(item, depth + 1);
    if (converted !== undefined) out[key] = converted;
  }
  return out;
}
function matchersFromOfficialRoutes(manifest) {
  const routes = manifest?.routes;
  if (!Array.isArray(routes)) return [];
  return routes.filter((route) => route?.pattern instanceof RegExp).map((route) => ({
    page: String(route.id ?? ''),
    regex: route.pattern.source,
    flags: route.pattern.flags,
    params: matcherJson(route.params ?? null) ?? null,
  }));
}
function selectOfficialMatcher(matchers, pathname) {
  for (const matcher of matchers) {
    try {
      if (new RegExp(matcher.regex, matcher.flags ?? '').test(pathname)) return matcher;
    } catch { /* an inapplicable official matcher is simply not selected */ }
  }
  return null;
}
async function loadServerEntryModule(file) {
  const require = createRequire(file);
  try {
    return require(file);
  } catch (error) {
    if (!['ERR_REQUIRE_ESM', 'ERR_REQUIRE_ASYNC_MODULE'].includes(error?.code)) throw error;
    return import(pathToFileURL(file).href);
  }
}
async function renderWebStyle(handler, owner) {
  const prepared = preparedRequest();
  if (prepared.mismatch) return prepared.result;
  const { request, headers, url } = prepared;
  const pending = [];
  const response = await handler.call(owner, new Request(url, {
    method: String(request.method ?? 'GET').toUpperCase(),
    headers,
  }), { waitUntil(promise) { pending.push(Promise.resolve(promise)); }, read: serverAsset });
  if (!(response instanceof Response)) throw new Error('built server handler did not return a Response');
  await Promise.allSettled(pending);
  return { status: response.status, headers: Object.fromEntries(response.headers), html: await response.text(), diagnostics, metrics: { wallMs: Math.round(wallClockNow() - started), rssBytes: process.memoryUsage().rss } };
}
/** What the entry gives, unless its timers reach their bound first. */
function beforeEndlessTimers(work) {
  return Promise.race([work, endlessTimers.then(() => {
    const error = new Error('the server entry gave no answer before its recurring timers reached their bound');
    error.code = 'endless-timers';
    throw error;
  })]);
}
let result;
try {
  await memoryCheckpoint('worker-start');
  const requestedWorkingDirectory = path.resolve(String(state.serverWorkingDirectory || root));
  process.cwd = () => requestedWorkingDirectory;
  const contract = state.serverContract;
  if (!contract || typeof contract !== 'object' || typeof contract.export !== 'string') {
    throw new Error('built server entry has no declared construction contract');
  }
  fixServerInputs((name) => {
    diagnostics.unseeded = [...new Set([...(diagnostics.unseeded ?? []), name])].sort();
  });
  const mod = await beforeEndlessTimers(loadServerEntryModule(entry));
  await memoryCheckpoint('entry-loaded');
  let manifest;
  if (contract.manifest && typeof contract.manifest === 'object') {
    try {
      const manifestModule = await importContractModule(contract.manifest.module);
      manifest = exportedValue(manifestModule, contract.manifest.export ?? 'default');
      const matchers = matchersFromOfficialRoutes(manifest);
      const pathname = new URL(requestUrlText, 'https://dui.local').pathname;
      runtimeRouteMatcher = selectOfficialMatcher(matchers, pathname);
      if (!runtimeRouteMatcher) {
        diagnostics.unresolvedInputs.push({ type: 'route-matcher-missing', pathname, reason: 'the official built route table has no matcher for the request URL' });
        result = { status: 0, headers: {}, html: '', diagnostics, metrics: { wallMs: Math.round(wallClockNow() - started) } };
      }
    } catch (error) {
      diagnostics.unresolvedInputs.push({ type: 'route-matcher-missing', reason: `official built route matcher module could not be executed: ${error instanceof Error ? error.message : String(error)}` });
      result = { status: 0, headers: {}, html: '', diagnostics, metrics: { wallMs: Math.round(wallClockNow() - started) } };
    }
  }
  if (!result) {
    const exported = exportedValue(mod, contract.export);
    if (typeof exported !== 'function') throw new Error('declared built server export is not constructable');
    const args = manifest === undefined ? [] : [manifest];
    let server;
    if (contract.construct === 'direct') server = exported;
    else if (contract.construct === 'factory') server = exported(...args);
    else if (contract.construct === 'class') server = new exported(...args);
    else throw new Error('declared built server construction kind is unsupported');
    if (contract.initialize && typeof server?.init === 'function') {
      await beforeEndlessTimers(server.init({
        env: state.serverEnv ?? {},
        read: contract.assetReader ? serverAsset : undefined,
      }));
    }
    await memoryCheckpoint('server-constructed');
    if (contract.invoke === 'node') {
      const handler = typeof server === 'function' ? server : server?.handler;
      if (typeof handler !== 'function') throw new Error('declared built server object has no node request handler');
      result = await renderNodeStyle(handler);
    } else {
      const invoke = String(contract.invoke ?? 'respond');
      const owner = server && typeof server === 'object' ? server : mod;
      const handler = typeof server === 'function' && invoke === 'respond' ? server : owner?.[invoke];
      if (typeof handler !== 'function') throw new Error('declared built server object has no web request handler');
      result = await beforeEndlessTimers(renderWebStyle(handler, owner));
    }
    await memoryCheckpoint('render-complete');
  }
} catch (error) {
  result = {
    status: 0,
    headers: {},
    html: '',
    diagnostics,
    error: {
      message: error instanceof Error ? error.message : String(error),
      code: error?.code,
      permission: error?.permission,
      resource: error?.resource,
      stack: typeof error?.stack === 'string' ? applicationStack(error.stack).split('\n').slice(0, 8) : undefined,
    },
    metrics: { wallMs: Math.round(wallClockNow() - started), rssBytes: process.memoryUsage().rss },
  };
}
stopServerTimers();
result.input = { root, entry, url: requestUrlText };
await memoryCheckpoint('before-serialization');
result.memory = memoryEvidence();
originalFs.mkdirSync(path.dirname(out), { recursive: true });
originalFs.writeFileSync(out, `${JSON.stringify(result)}\n`);
console.log(JSON.stringify({ out, status: result.status, bytes: result.html?.length ?? 0, unresolved: diagnostics.unresolvedInputs.length, error: result.error?.message }));
