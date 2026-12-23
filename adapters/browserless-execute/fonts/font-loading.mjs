// Loading the sources of a face from declared, local or recorded bytes.
import { createHash } from 'node:crypto';
import parseDataUrl from 'data-urls';
import { remoteBodyBytes } from '../remote-rules.mjs';
import { readArtifact, state } from '../host/artifacts.mjs';
import { network } from '../network/ledger.mjs';
import { pendingRemoteRequest } from '../network/request-facts.mjs';
import { documentBaseUrl, executedOrigin, resolveLocal } from '../network/served-resources.mjs';
import { fontFormatHintAccepted, fontTechSupported, parseFontData } from './font-binary.mjs';

const fontNetworkLedger = new Set();

export function fontHash(bytes) {
  return createHash('sha256').update(bytes).digest('hex');
}
export function copyBufferSource(source) {
  if (ArrayBuffer.isView(source)) {
    return Buffer.from(new Uint8Array(source.buffer, source.byteOffset, source.byteLength));
  }
  if (source instanceof ArrayBuffer || Object.prototype.toString.call(source) === '[object ArrayBuffer]') {
    return Buffer.from(new Uint8Array(source));
  }
  return null;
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
function dataFontSource(internal, source, absolute, common) {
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
function artifactFontSource(internal, source, absolute, common) {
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
function recordedFontSource(internal, source, absolute, common) {
  const refuse = (reason) => {
    noteFontNetwork('failed', absolute, { source: 'remote-resource', reason });
    return fontSourceResolution({ ...common, outcome: 'failure', reason }, internal);
  };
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
    return refuse('the recorded response was not fetched in CORS font mode');
  }
  if (entry.accessControlAllowOrigin !== '*') {
    return refuse('the remote font response lacks origin-independent Access-Control-Allow-Origin: *');
  }
  const bytes = remoteBodyBytes(entry) ? Buffer.from(remoteBodyBytes(entry)) : null;
  const sha256 = bytes ? fontHash(bytes) : null;
  if (!bytes || sha256 !== entry.sha256) {
    return refuse('the recorded remote font bytes are missing or contradict their content hash');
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
  if (absolute.startsWith('data:')) return dataFontSource(internal, source, absolute, common);
  if (new URL(absolute).origin === executedOrigin() || absolute.startsWith('file:')) {
    return artifactFontSource(internal, source, absolute, common);
  }
  return recordedFontSource(internal, source, absolute, common);
}
export function chooseFontSource(internal) {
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
