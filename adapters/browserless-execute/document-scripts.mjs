// A producer may archive public, anonymous responses alongside the build.
// The caller supplies a bounded artifact reader. Nothing here resolves URLs
// to local filenames, consults a package registry or contacts the network.
import { createHash } from 'node:crypto';

const utf8 = new TextDecoder('utf-8', { fatal: true });
const digest = bytes => createHash('sha256').update(bytes).digest('hex');
function requireProof(ok, reason) {
  if (!ok) throw new Error(reason);
}

export function checkIntegrity(bytes, value) {
  if (value === null) return;
  // Reject unsupported metadata. A weaker digest cannot rescue a stronger
  // mismatch, and multiple alternatives at the strongest level are allowed.
  const hashes = value.trim().split(/\s+/).map(token => {
    const match = /^(sha256|sha384|sha512)-([a-zA-Z0-9+/]+={0,2})$/.exec(token);
    requireProof(match, 'script-integrity-unsupported');
    return match;
  });
  const algorithm = ['sha512', 'sha384', 'sha256'].find(a => hashes.some(h => h[1] === a));
  const expected = createHash(algorithm).update(bytes).digest('base64');
  requireProof(hashes.some(h => h[1] === algorithm && h[2] === expected), 'script-integrity-mismatch');
}

export function recordedScripts(htmlHash, requests, read) {
  requireProof(requests.length <= 32, 'script-count-limit');
  const manifest = JSON.parse(utf8.decode(read(htmlHash + '.json', 65536)));
  requireProof(manifest?.version === 1 && manifest.htmlSha256 === htmlHash &&
    Array.isArray(manifest.responses) && manifest.responses.length <= 32, 'script-manifest-invalid');
  const entries = new Map();
  for (const r of manifest.responses) {
    requireProof(typeof r?.url === 'string' && !entries.has(r.url) && r.finalUrl === r.url &&
      r.status === 200 && r.redirected === false && r.accessControlAllowOrigin === '*' &&
      typeof r.contentType === 'string' &&
      /^(?:text|application)\/javascript(?:;[ \t]*charset[ \t]*=[ \t]*(?:"utf-8"|utf-8))?$/i.test(r.contentType) &&
      typeof r.sha256 === 'string' && /^[a-f0-9]{64}$/.test(r.sha256), 'script-response-invalid');
    entries.set(r.url, r.sha256);
  }
  const bodies = new Map();
  const resolved = new Map();
  let remaining = 8 * 1024 * 1024;
  for (const { script, url } of requests) {
    const sha256 = entries.get(url.href);
    requireProof(sha256 && url.protocol === 'https:' && !url.username && !url.password &&
      !url.href.includes('#') && !script.hasAttribute('async') && !script.hasAttribute('defer') &&
      script.getAttribute('crossorigin')?.toLowerCase() === 'anonymous' &&
      !script.hasAttribute('charset') && !script.hasAttribute('attributionsrc'), 'script-request-unproven');
    if (!bodies.has(sha256)) {
      const bytes = read(sha256 + '.js', Math.min(remaining, 2 * 1024 * 1024));
      requireProof(digest(bytes) === sha256, 'script-body-mismatch');
      remaining -= bytes.length;
      bodies.set(sha256, bytes);
    }
    const bytes = bodies.get(sha256);
    checkIntegrity(bytes, script.getAttribute('integrity'));
    resolved.set(script, {
      source: utf8.decode(bytes), sha256, href: url.href,
      integrity: script.getAttribute('integrity'),
    });
  }
  requireProof(entries.size === new Set(requests.map(r => r.url.href)).size, 'script-manifest-unmatched');
  return resolved;
}

export function classicScriptUrl(script, base, window, baseUrl) {
  // A later base cannot affect an earlier parser-inserted script.
  const beforeBase = base && (script.compareDocumentPosition(base) & window.Node.DOCUMENT_POSITION_FOLLOWING);
  try { return new URL(script.getAttribute('src'), beforeBase ? baseUrl : window.document.baseURI); }
  catch { return null; }
}

export function executableClassicScript(script) {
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
