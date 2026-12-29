// Which declared, local or recorded resource answers a URL. This also runs while the
// document is still being constructed, so it owns the late binding to its window.
import { existsSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import idlUtils from 'jsdom/lib/generated/idl/utils.js';
import { mimeEssence } from '../remote-rules.mjs';
import {
  assetPrefix, insideRoot, mountedAsset, remoteResources, servedContentType, state,
} from '../host/artifacts.mjs';
import { baseUrl, root } from '../host/options.mts';
import { fetchServed, servedFile, servedOrigin } from './served-origin.mts';

// jsdom can ask for a subresource while the JSDOM constructor is still returning, before
// this module's `window` binding is initialized. Resource resolution therefore uses this
// earlier var binding, assigned right after construction, and falls back to the input base URL.
var windowForResources;
export function bindWindowForResources(created) {
  windowForResources = created;
}

// The HTML parser's document mode for a document, or null when jsdom does not expose it.
export function documentParsingMode(document) {
  try {
    const mode = idlUtils.implForWrapper(document)?._mode;
    return mode === 'quirks' || mode === 'limited-quirks' || mode === 'no-quirks' ? mode : null;
  } catch {
    return null;
  }
}
// jsdom only fetches on behalf of a `link` (an external stylesheet) or a `style` (its
// imports) when it fetches a stylesheet.
export function stylesheetFetchOwner(element) {
  return element?.localName === 'link' || element?.localName === 'style';
}
// HTML "process the linked resource" for a stylesheet: a response whose Content-Type is
// not text/css is refused, unless the document is in quirks mode and the response is
// same-origin (every file this loader serves is). A refused sheet contributes no rules and
// its link fires `error`.
export function stylesheetResponseDecision(file, href, document) {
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
export function remoteResourceEntry(urlText) {
  let href;
  try {
    const url = new URL(urlText, baseUrl);
    if (url.protocol === 'blob:') return undefined;
    url.hash = '';
    href = url.href;
  } catch {
    return undefined;
  }
  return Object.prototype.hasOwnProperty.call(remoteResources, href) ? remoteResources[href] : undefined;
}

export function documentBaseUrl() {
  return windowForResources?.document?.baseURI || baseUrl;
}
export function absoluteRequestUrl(urlText) {
  try {
    const url = new URL(String(urlText), documentBaseUrl());
    url.hash = '';
    return url.href;
  } catch {
    return null;
  }
}
export function executedOrigin() {
  try { return new URL(windowForResources.location?.href ?? baseUrl).origin; } catch { return new URL(baseUrl).origin; }
}
export function crossOriginUrl(urlText) {
  try { return new URL(urlText).origin !== executedOrigin(); } catch { return false; }
}

/** The file an element of the page fetches: a running server is asked again for it. */
export function fetchLocal(urlText, exactRoot, destination) {
  return resolveLocal(urlText, exactRoot, destination, fetchServed);
}
export function resolveLocal(urlText, exactRoot = false, destination = undefined, served = servedFile) {
  let url;
  try { url = new URL(urlText, documentBaseUrl()); } catch { return null; }
  if (url.protocol === 'blob:') return null;
  if (assetPrefix) return mountedAsset(url);
  if (url.protocol === "file:") {
    try {
      const direct = fileURLToPath(url);
      if (insideRoot(direct) && existsSync(direct)) return realpathSync(direct);
    } catch { return null; }
    return null;
  }
  if (url.origin !== new URL(baseUrl).origin) return null;
  if (servedOrigin) {
    url.hash = '';
    return served(url.href, destination ?? 'empty')?.file ?? null;
  }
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
export function resourceEntry(urlText, fact = null) {
  const resources = state.environment?.resources ?? state.resources ?? {};
  let absolute;
  let pathname = null;
  let pathWithQuery = null;
  let sameOrigin = false;
  try {
    absolute = new URL(urlText, baseUrl).href;
    const parsed = new URL(absolute);
    if (parsed.protocol === 'blob:') return undefined;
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
