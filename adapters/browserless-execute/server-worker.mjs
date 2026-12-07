#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';
import { Readable, Writable } from 'node:stream';
import { createRequire, register as registerModuleHooks } from 'node:module';
import { AsyncLocalStorage } from 'node:async_hooks';
import { fileURLToPath, pathToFileURL } from 'node:url';
import Module from 'node:module';

function opt(name) {
  const i = process.argv.indexOf(name);
  return i >= 0 ? process.argv[i + 1] : undefined;
}
const root = path.resolve(opt('--root') ?? '');
const entry = path.resolve(opt('--entry') ?? '');
const requestUrlText = opt('--url') ?? '/';
const statePath = opt('--state-json');
const out = path.resolve(opt('--out') ?? 'server-render.json');
if (!root || !entry || !statePath) {
  console.error('usage: server-worker.mjs --root DIR --entry FILE --url PATH --state-json state.json --out render.json');
  process.exit(2);
}
const tempRoot = path.dirname(out);
const state = JSON.parse(fs.readFileSync(statePath, 'utf8'));
const started = performance.now();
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
const readRoots = [root, ...(Array.isArray(state.serverReadRoots) ? state.serverReadRoots : [])]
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
      return original.apply(this, args);
    };
  }
}
const originalLoad = Module._load;
const blockedModules = new Set(['net', 'node:net', 'tls', 'node:tls', 'http', 'node:http', 'https', 'node:https', 'http2', 'node:http2', 'dns', 'node:dns', 'dns/promises', 'node:dns/promises', 'child_process', 'node:child_process', 'worker_threads', 'node:worker_threads', 'dgram', 'node:dgram', 'cluster', 'node:cluster']);
const moduleHookSource = `const blocked = new Set(${JSON.stringify([...blockedModules])});
export async function resolve(specifier, context, nextResolve) {
  if (blocked.has(specifier)) throw new Error('server-render builtin is unavailable in the confined worker: ' + specifier);
  return nextResolve(specifier, context);
}
`;
registerModuleHooks(`data:text/javascript,${encodeURIComponent(moduleHookSource)}`, import.meta.url);
if (typeof process.getBuiltinModule === 'function') {
  const originalGetBuiltinModule = process.getBuiltinModule.bind(process);
  process.getBuiltinModule = function confinedGetBuiltinModule(name) {
    if (blockedModules.has(String(name))) {
      if (diagnostics.blocked.length < 64) diagnostics.blocked.push({ type: 'builtin', name: String(name) });
      const error = new Error(`server-render builtin is unavailable in the confined worker: ${name}`);
      error.code = 'ERR_DUI_BLOCKED_BUILTIN';
      throw error;
    }
    return originalGetBuiltinModule(name);
  };
}
Module._load = function confinedModuleLoad(request, parent, isMain) {
  if (blockedModules.has(request)) {
    if (diagnostics.blocked.length < 64) diagnostics.blocked.push({ type: 'builtin', name: request });
    const error = new Error(`server-render builtin is unavailable in the confined worker: ${request}`);
    error.code = 'ERR_DUI_BLOCKED_BUILTIN';
    throw error;
  }
  return originalLoad.call(this, request, parent, isMain);
};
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
function routeMatches(pattern, pathname) {
  if (!pattern) return true;
  const clean = (value) => {
    const text = String(value ?? '').replace(/\/+$/, '') || '/';
    return text.split('/').filter(Boolean);
  };
  const expected = clean(pattern);
  const actual = clean(pathname);
  let i = 0;
  for (; i < expected.length; i += 1) {
    const part = expected[i];
    if (part.startsWith('[[...') && part.endsWith(']]')) return true;
    if (part.startsWith('[...') && part.endsWith(']')) return actual.length > i;
    if (i >= actual.length) return false;
    if (!(part.startsWith('[') && part.endsWith(']')) && part !== actual[i]) return false;
  }
  return i === actual.length;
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
async function renderNodeStyle(handler) {
  const { request, headers } = headerInput();
  const base = 'https://dui.local';
  const url = new URL(requestUrlText, base);
  for (const [name, value] of Object.entries(request.searchParams ?? {})) {
    url.searchParams.delete(name);
    for (const item of Array.isArray(value) ? value : [value]) if (item !== null && item !== undefined) url.searchParams.append(name, String(item));
  }
  const target = `${url.pathname}${url.search}`;
  const routePattern = state.serverRoute ?? state.server?.route;
  if (!routeMatches(routePattern, url.pathname)) {
    diagnostics.unresolvedInputs.push({ type: 'route-mismatch', route: routePattern, pathname: url.pathname, reason: 'request URL does not match the emitted server entry route' });
    return { status: 0, headers: {}, html: '', diagnostics, metrics: { wallMs: Math.round(performance.now() - started) } };
  }
  const req = new MemoryRequest(target, String(request.method ?? 'GET').toUpperCase(), headers);
  const res = new MemoryResponse();
  const pending = [];
  const ctx = { waitUntil(promise) { pending.push(Promise.resolve(promise)); } };
  await handler(req, res, ctx);
  if (!res.writableEnded) {
    await Promise.race([new Promise((resolve) => res.once('finish', resolve)), new Promise((resolve) => setTimeout(resolve, 1000))]);
  }
  await Promise.allSettled(pending);
  const html = Buffer.concat(res.buffers).toString('utf8');
  return { status: res.statusCode ?? 0, headers: res.getHeaders(), html, diagnostics, metrics: { wallMs: Math.round(performance.now() - started), rssBytes: process.memoryUsage().rss } };
}
function serverAsset(file) {
  const clean = String(file ?? '').replace(/^\/+/, '');
  if (!clean || clean.includes('\0') || clean.split('/').includes('..')) return null;
  const entryDir = path.dirname(entry);
  const candidates = [
    path.join(root, clean),
    path.join(root, 'client', clean),
    path.join(root, 'server', clean),
    path.join(entryDir, clean),
    path.join(entryDir, '..', 'client', clean),
  ];
  for (const candidate of candidates) {
    if (readAllowed(candidate) && originalFs.existsSync(candidate)) return originalFs.createReadStream(candidate);
  }
  return null;
}
async function loadServerModule(file) {
  try {
    return createRequire(file)(file);
  } catch (error) {
    if (!['ERR_REQUIRE_ESM', 'ERR_REQUIRE_ASYNC_MODULE'].includes(error?.code)) throw error;
    return import(pathToFileURL(file).href);
  }
}
async function loadSiblingManifest(file) {
  const manifest = path.join(path.dirname(file), 'manifest.js');
  if (!originalFs.existsSync(manifest) || !readAllowed(manifest)) return null;
  return import(pathToFileURL(manifest).href);
}
async function renderWebStyle(handler, owner) {
  const { headers } = headerInput();
  const response = await handler.call(owner, new Request(new URL(requestUrlText, 'https://dui.local'), { method: 'GET', headers }), { waitUntil() {}, read: serverAsset });
  if (!(response instanceof Response)) throw new Error('built server handler did not return a Response');
  return { status: response.status, headers: Object.fromEntries(response.headers), html: await response.text(), diagnostics, metrics: { wallMs: Math.round(performance.now() - started), rssBytes: process.memoryUsage().rss } };
}
let result;
try {
  process.chdir(root);
  const mod = await loadServerModule(entry);
  if (typeof mod.handler === 'function') {
    result = await renderNodeStyle(mod.handler);
  } else if (typeof mod.create_server === 'function') {
    const manifestModule = await loadSiblingManifest(entry);
    const manifest = manifestModule?.manifest ?? manifestModule?.default ?? manifestModule;
    if (!manifest) throw new Error('built server factory has no sibling manifest');
    const server = mod.create_server(manifest);
    if (typeof server?.init === 'function') await server.init({ env: state.serverEnv ?? {}, read: serverAsset });
    if (typeof server?.respond !== 'function') throw new Error('built server factory produced no respond handler');
    result = await renderWebStyle(server.respond, server);
  } else if (typeof mod.respond === 'function') {
    result = await renderWebStyle(mod.respond, mod);
  } else if (typeof mod.default?.respond === 'function') {
    result = await renderWebStyle(mod.default.respond, mod.default);
  } else if (typeof mod.Server === 'function') {
    const manifestModule = await loadSiblingManifest(entry);
    const manifest = manifestModule?.manifest ?? manifestModule?.default ?? manifestModule;
    const server = manifest ? new mod.Server(manifest) : new mod.Server();
    if (typeof server.init === 'function') await server.init({ env: state.serverEnv ?? {}, read: serverAsset });
    if (typeof server.respond !== 'function') throw new Error('built server class produced no respond handler');
    result = await renderWebStyle(server.respond, server);
  } else {
    throw new Error('built server entry exports no recognized request handler');
  }
} catch (error) {
  result = {
    status: 0,
    headers: {},
    html: '',
    diagnostics,
    error: { message: error instanceof Error ? error.message : String(error), code: error?.code },
    metrics: { wallMs: Math.round(performance.now() - started), rssBytes: process.memoryUsage().rss },
  };
}
result.input = { root, entry, url: requestUrlText };
originalFs.mkdirSync(path.dirname(out), { recursive: true });
originalFs.writeFileSync(out, `${JSON.stringify(result, null, 2)}\n`);
console.log(JSON.stringify({ out, status: result.status, bytes: result.html?.length ?? 0, unresolved: diagnostics.unresolvedInputs.length, error: result.error?.message }));
