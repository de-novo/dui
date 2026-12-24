// The module graph of the build: resolution, linking and evaluation.
import { existsSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import vm from 'node:vm';
import {
  assetPrefix, insideRoot, moduleFileError, moduleLoadError, mountedAsset, readArtifact, rootReal,
} from '../host/artifacts.mjs';
import { baseUrl, htmlPath, root } from '../host/options.mjs';
import { context } from '../host/sandbox.mjs';
import { requestServed, servedAt, servedFile, servedOrigin } from '../network/served-origin.mts';
import { documentBaseUrl } from '../network/served-resources.mjs';

export const moduleCache = new Map();
export const moduleRecords = new WeakMap();
export function asFileUrl(file) {
  return pathToFileURL(file).href;
}
export function asWebUrl(file) {
  const served = servedAt(file);
  if (served) return served.url;
  const normalized = path.normalize(file);
  if (insideRoot(normalized)) {
    const relative = path.relative(assetPrefix ? rootReal : root, normalized).split(path.sep).map(encodeURIComponent).join('/');
    return new URL((assetPrefix ?? '/') + relative, baseUrl).href;
  }
  throw new Error('module URL lies outside the artifact root');
}
// The URL a specifier names on a page of a running server, or null for another origin.
function servedModuleUrl(specifier, referrerFile) {
  if (!/^(?:\.{0,2}\/|https?:)/.test(specifier)) return null;
  const url = new URL(specifier, (referrerFile && servedAt(referrerFile)?.url) || documentBaseUrl());
  url.hash = '';
  return url.origin === servedOrigin ? url.href : null;
}
export function resolveSpecifier(specifier, referrerFile, moduleRole = 'dependency') {
  if (servedOrigin) {
    if (servedAt(specifier)) return specifier;
    const url = servedModuleUrl(specifier, referrerFile);
    if (!url) throw moduleLoadError(`unsupported module specifier ${specifier}`);
    const served = servedFile(url);
    if (!served) throw moduleLoadError(`the local server has no module ${url}`);
    return served.file;
  }
  if (assetPrefix) {
    const referrer = referrerFile && referrerFile !== path.resolve(htmlPath)
      ? asWebUrl(referrerFile) : documentBaseUrl();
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
  if (servedOrigin) return resolveSpecifier(specifier, htmlFile);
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
  if (servedOrigin) return instantiateModule(resolved);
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
export function instantiateModule(specifier, referrerFile = null, role = 'dependency') {
  const resolved = resolveSpecifier(specifier, referrerFile, role);
  if (/^(node:|https?:|data:|blob:)/.test(resolved)) throw new Error(`unsupported external module ${resolved}`);
  const file = path.normalize(resolved);
  const cached = moduleCache.get(file);
  if (cached) return cached.mod;
  if (!insideRoot(file) || !existsSync(file)) throw moduleFileError(file, role);
  if (!servedOrigin && /\.css($|\?)/.test(file)) {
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
  if (servedOrigin) {
    // Every import is on its way before the first one is waited for.
    for (const request of mod.moduleRequests) {
      const url = servedModuleUrl(moduleRequestSpecifier(request), file);
      if (url) requestServed(url);
    }
  }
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
export function linkModule(mod) {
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
  if (!servedOrigin && /^https?:/.test(spec)) {
    const url = new URL(spec);
    if (!url.username && !url.password && !url.search && !url.hash &&
        url.origin === new URL(baseUrl).origin) {
      return finishDynamicModule(instantiateResolvedModule(resolveHtmlModuleSpecifier(spec, referrerFile)));
    }
  }
  return finishDynamicModule(instantiateModule(spec, referrerFile));
}
export async function loadDynamicHtmlModule(spec, htmlFile) {
  return finishDynamicModule(instantiateResolvedModule(resolveHtmlModuleSpecifier(spec, htmlFile)));
}
export async function linkInlineModule(mod, referrerFile) {
  const dependencies = new Map();
  for (const request of mod.moduleRequests) {
    const childSpecifier = moduleRequestSpecifier(request);
    dependencies.set(childSpecifier, instantiateModule(childSpecifier, referrerFile));
  }
  const inlineRecord = { file: referrerFile, mod, dependencies, linkPromise: null, evalPromise: null };
  moduleRecords.set(mod, inlineRecord);
  await linkRegisteredModule(inlineRecord);
}
