// The served build files and the declared state: the only inputs this process reads. Every
// file read goes through `readArtifact`, which records the bytes that were consumed.
import { copyFileSync, lstatSync, readFileSync, realpathSync, statSync } from 'node:fs';
import path from 'node:path';
import servedContentTypeTable from '../../../rules/served-content-types.v1.json' with { type: 'json' };
import { servedAt, servedFile } from '../network/served-origin.mts';
import { sha256Hex } from './digest.mjs';
import { baseUrl, htmlPath, root, servedMode, statePath } from './options.mjs';

// Hash the actual bytes passed to the runtime, including lazy imports. A
// post-run stat cannot identify the bytes consumed during a concurrent build.
// Paths travel only to the host, which checks containment and strips this
// private field before returning application evidence.
export const artifactReads = new Map();
export let artifactConflict = false;
export function readArtifact(file, encoding, kind = 'asset') {
  const bytes = readFileSync(file);
  // Local resource resolution can return a canonical path even when the
  // CLI's temporary directory has a platform alias (for example /var).
  let relative = '';
  if (kind === 'asset') {
    const base = file.startsWith(rootReal + path.sep) ? rootReal : root;
    relative = path.relative(base, file).split(path.sep).join('/');
  }
  const key = kind + ':' + relative;
  const digest = sha256Hex(bytes);
  const prior = artifactReads.get(key);
  if ((prior && prior.sha256 !== digest) || (!prior && artifactReads.size >= 8192) ||
      Buffer.byteLength(relative) > 4096) {
    artifactConflict = true;
  } else if (!prior) {
    artifactReads.set(key, { kind, relative, sha256: digest });
  }
  return encoding ? bytes.toString(encoding) : bytes;
}
if (servedMode) {
  const page = servedFile(baseUrl, 'document');
  if (!page) throw new Error(`the local server does not answer ${baseUrl}`);
  copyFileSync(page.file, htmlPath);
}
export const html = readArtifact(htmlPath, 'utf8', 'html');
export const state = statePath ? JSON.parse(readFileSync(statePath, 'utf8')) : {};
// Remote stylesheets the shell read before execution (#935), keyed by absolute URL. This
// process never uses the network: a remote URL is answered only from this input.
export const remoteResources = state.environment?.remoteResources ?? {};
export const rootReal = realpathSync(root);
export const assetPrefix = state._duiAssetPrefix;
if (assetPrefix !== undefined && (typeof assetPrefix !== 'string' || assetPrefix.length > 1024 ||
    !/^\/(?:[a-zA-Z0-9._~-]+\/)+$/.test(assetPrefix) ||
    assetPrefix.split('/').some(part => part === '.' || part === '..'))) {
  throw new Error('invalid artifact asset prefix');
}

// The public asset directory is independent of the selected page URL. A missing
// binding must never retry against dist, a suffix match, or a different origin.
export function mountedAsset(url, moduleRole) {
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

// The frames of every stack ask for the same few files. A file does not move while the page runs;
// one that is not there yet can still come.
const realFiles = new Map();
function realFile(file) {
  let real = realFiles.get(file);
  if (real === undefined) {
    try {
      real = realpathSync(file);
    } catch {
      return path.normalize(file);
    }
    realFiles.set(file, real);
  }
  return real;
}

export function insideRoot(file, base = rootReal) {
  const real = realFile(file);
  return real === base || real.startsWith(base + path.sep);
}

// Errors the module loader raises itself because a requested module file cannot be
// loaded (missing, or outside the artifact root). They carry a structured phase so the
// host never classifies failures by message text.
export const moduleLoadErrors = new WeakMap();
export function moduleLoadError(message, missing = null) {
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
export function moduleFileError(file, role) {
  if (!missingArtifactFile(file)) return moduleLoadError('module unavailable under the artifact root');
  const message = role === 'entry'
    ? 'Client entry file missing. Select the matching compiled output directory.'
    : 'Imported module missing. Check that the compiled output includes all dependencies.';
  return moduleLoadError(message, { role, message });
}

// The content type this executor's resource loader serves a local file with, from the
// data table. `null` means the loader has no type for it: the response carries no
// content type, and decisions that depend on one stay unknown.
export function servedContentType(file) {
  const served = servedAt(file);
  if (served) return served.type;
  const extension = path.extname(file).toLowerCase();
  const table = servedContentTypeTable.extensions ?? {};
  return extension && Object.prototype.hasOwnProperty.call(table, extension) ? table[extension] : null;
}
