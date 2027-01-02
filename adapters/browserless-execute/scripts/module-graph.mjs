// The module graph of the build: resolution, linking and evaluation.
import { existsSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import vm from 'node:vm';
import {
  assetPrefix, insideRoot, moduleFileError, moduleLoadError, mountedAsset, readArtifact, rootReal,
} from '../host/artifacts.mjs';
import { baseUrl, htmlPath, root } from '../host/options.mts';
import { context, window } from '../host/sandbox.mjs';
import { documentBlobScripts } from './blob-mode.mts';
import { readBlobScript } from '../network/blob-urls.mts';
import { network } from '../network/ledger.mts';
import { requestServed, scriptAddresses, servedAt, servedOrigin } from '../network/served-origin.mts';
import { documentBaseUrl } from '../network/served-resources.mts';
import { hasImportMap, moduleAddress } from './document-import-map.mts';
import { dataModule, moduleDestination, moduleType } from './module-types.mts';
import { servedImport } from './served-imports.mts';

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
// The address of the script that imports: a page's own scripts resolve against the document.
function referrerAddress(referrerFile) {
  return (referrerFile && servedAt(referrerFile)?.url) || documentBaseUrl();
}
function servedModuleFile(specifier, referrerFile, type) {
  const url = new URL(moduleAddress(specifier, referrerAddress(referrerFile)));
  if (url.protocol === 'blob:') return url.href;
  url.hash = '';
  if (url.origin !== servedOrigin) throw moduleLoadError(`unsupported module address ${url.href}`);
  return servedImport(url, type);
}
// What the import map of a build makes of a specifier; without a rule for it, itself.
function mappedSpecifier(specifier, referrerFile) {
  if (!hasImportMap() || specifier.startsWith('file:')) return specifier;
  const base = referrerFile && insideRoot(referrerFile) && referrerFile !== path.resolve(htmlPath)
    ? asWebUrl(referrerFile) : documentBaseUrl();
  const url = new URL(moduleAddress(specifier, base));
  if (url.protocol === 'blob:') return url.href;
  return url.origin === new URL(baseUrl).origin ? decodeURIComponent(url.pathname) : url.href;
}
export function resolveSpecifier(named, referrerFile, moduleRole = 'dependency', type = 'javascript') {
  const address = URL.parse(named);
  if (address?.protocol === 'blob:') return address.href;
  if (servedOrigin) {
    return servedAt(named) ? named : servedModuleFile(named, referrerFile, type);
  }
  const specifier = assetPrefix ? named : mappedSpecifier(named, referrerFile);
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
  const direct = resolveSpecifier(specifier, htmlFile);
  if (direct.startsWith('blob:')) return direct;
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
  if (documentBlobScripts && resolved.startsWith('blob:')) return instantiateModule(resolved);
  if (assetPrefix) return instantiateModule(asWebUrl(resolved));
  const file = path.normalize(resolved);
  if (!/^(node:|https?:|data:|blob:)/.test(resolved) && insideRoot(file)) {
    return instantiateModule(`/${path.relative(root, file).split(path.sep).join('/')}`);
  }
  return instantiateModule(resolved);
}
// The same specifier can name a script and, with another type, its data.
const requestKey = (specifier, attributes) => `${moduleType(attributes)} ${specifier}`;
// Every import is on its way before the first one is waited for. What cannot be resolved fails later.
function requestImports(mod, file) {
  for (const { specifier, attributes } of mod.moduleRequests) {
    try {
      const url = new URL(moduleAddress(specifier, referrerAddress(file)));
      url.hash = '';
      if (url.protocol !== 'blob:' && url.origin === servedOrigin) requestServed(url.href, moduleDestination(moduleType(attributes)));
    } catch { /* The import itself reports it. */ }
  }
}
function instantiateImports(mod, dependencies, file) {
  if (servedOrigin) requestImports(mod, file);
  for (const { specifier, attributes } of mod.moduleRequests) {
    dependencies.set(requestKey(specifier, attributes),
      instantiateModule(specifier, file, 'dependency', moduleType(attributes)));
  }
}
function registerModule(file, mod, key = file) {
  const record = { file, mod, dependencies: new Map(), linkPromise: null, evalPromise: null };
  moduleCache.set(key, record);
  moduleRecords.set(mod, record);
  return record;
}
// A blob identifier is never a path. Keep the graph inside the page's object URL store.
function blobModule(address, type) {
  if (type !== 'javascript') throw moduleLoadError('unsupported blob module type');
  const cached = moduleCache.get(address);
  if (cached) return cached.mod;
  const answer = readBlobScript(window, new URL(address), { type: 'module', url: address }, false);
  if (!answer || !('source' in answer)) throw moduleLoadError(answer?.reason ?? 'blob module unavailable');
  const mod = new vm.SourceTextModule(answer.source, {
    context,
    identifier: address,
    initializeImportMeta(meta) { meta.url = address; },
    importModuleDynamically: (name, _, attributes) =>
      finishDynamicModule(instantiateModule(name, address, 'dependency', moduleType(attributes))),
  });
  const record = registerModule(address, mod);
  try {
    for (const { specifier, attributes } of mod.moduleRequests) {
      record.dependencies.set(requestKey(specifier, attributes),
        instantiateModule(specifier, address, 'dependency', moduleType(attributes)));
    }
  } catch (error) {
    moduleCache.delete(address);
    throw error;
  }
  return mod;
}
// An import resolved to an absolute file can also lack a referrer. Only
// the document entry loop can designate a request as an entry.
export function instantiateModule(specifier, referrerFile = null, role = 'dependency', type = 'javascript') {
  if (documentBlobScripts && referrerFile?.startsWith('blob:') && URL.parse(specifier)?.protocol !== 'blob:') {
    throw moduleLoadError('unsupported import from a blob URL');
  }
  const resolved = resolveSpecifier(specifier, referrerFile, role, type);
  if (resolved.startsWith('blob:')) {
    if (documentBlobScripts) return blobModule(resolved, type);
    const reason = 'blob URL unavailable for document modules';
    network.pending.push({ type: 'module', source: 'unavailable', url: 'blob:', reason });
    throw moduleLoadError(reason);
  }
  if (/^(node:|https?:|data:|blob:)/.test(resolved)) throw new Error(`unsupported external module ${resolved}`);
  const file = path.normalize(resolved);
  const cached = moduleCache.get(type === 'javascript' ? file : `${type} ${file}`);
  if (cached) return cached.mod;
  if (!insideRoot(file) || !existsSync(file)) throw moduleFileError(file, role);
  if (type !== 'javascript') {
    const data = dataModule(type, readArtifact(file, 'utf8'), asFileUrl(file), asWebUrl(file));
    registerModule(file, data, `${type} ${file}`);
    return data;
  }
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
        if (servedOrigin) return moduleAddress(spec, asWebUrl(file));
        const r = resolveSpecifier(spec, file);
        return /^[a-z]+:/.test(r) ? r : asWebUrl(r);
      };
    },
    importModuleDynamically: async (spec, _referencingModule, attributes) => loadDynamicModule(spec, file, attributes),
  });
  if (servedOrigin) scriptAddresses.add(asWebUrl(file));
  const record = registerModule(file, mod);
  instantiateImports(mod, record.dependencies, file);
  return mod;
}
function dependencyFor(specifier, attributes, referencingModule, fallbackRecord) {
  const record = moduleRecords.get(referencingModule) ?? fallbackRecord;
  const dependency = record?.dependencies.get(requestKey(specifier, attributes));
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
        await record.mod.link((specifier, referencingModule, { attributes }) =>
          dependencyFor(specifier, attributes, referencingModule, record),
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
async function loadDynamicModule(spec, referrerFile, attributes) {
  const type = moduleType(attributes);
  if (type !== 'javascript') return finishDynamicModule(instantiateModule(spec, referrerFile, 'dependency', type));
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
export async function loadDynamicHtmlModule(spec, htmlFile, attributes) {
  if (documentBlobScripts && htmlFile?.startsWith('blob:')) {
    return finishDynamicModule(instantiateModule(spec, htmlFile, 'dependency', moduleType(attributes)));
  }
  if (servedOrigin || attributes?.type) return loadDynamicModule(spec, htmlFile, attributes);
  return finishDynamicModule(instantiateResolvedModule(resolveHtmlModuleSpecifier(spec, htmlFile)));
}
export async function linkInlineModule(mod, referrerFile) {
  const dependencies = new Map();
  instantiateImports(mod, dependencies, referrerFile);
  const inlineRecord = { file: referrerFile, mod, dependencies, linkPromise: null, evalPromise: null };
  moduleRecords.set(mod, inlineRecord);
  await linkRegisteredModule(inlineRecord);
}
