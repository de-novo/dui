// Resources of SVG image and use elements.
import { scriptObserver } from '../host/script-observers.mts';
import { imageResponseDecision } from '../remote-rules.mjs';
import { readArtifact, servedContentType } from '../host/artifacts.mjs';
import { isElement } from '../host/node-type.mts';
import { window } from '../host/sandbox.mjs';
import { network } from '../network/ledger.mts';
import { elementRequestFacts, ineligibleRemoteRequestReason } from '../network/request-facts.mts';
import { answerDeclaredResource } from '../network/responses.mts';
import {
  absoluteRequestUrl, crossOriginUrl, executedOrigin, remoteResourceEntry, resolveLocal,
  resourceEntry,
} from '../network/served-resources.mts';
import { scheduleVirtual } from '../time/timer-arguments.mts';

const externalResourceStates = new WeakMap();
const externalResourceLedger = new Set();
// A link with the icon keyword is not a document resource (#1484). The HTML Standard gives it
// fetch setup steps but no steps that process the response for the document, so no load or
// error event reaches the element, and the icon is only used for the browser's own interface.
// It never draws in the viewport. The reference engine was checked: headless Chrome may fetch
// icons for its own interface, but no load or error handler at the element runs. Requesting it
// here would run handlers the reference never runs, and an unavailable icon would block a screen
// it cannot change.
function externalResourceSpec(element) {
  if (!isElement(element)) return null;
  if (element.localName === 'image') {
    const href = element.getAttribute('href') ?? element.getAttribute('xlink:href') ?? '';
    return { type: 'svg-image', url: href };
  }
  if (element.localName === 'use') {
    const href = element.getAttribute('href') ?? element.getAttribute('xlink:href') ?? '';
    return { type: 'svg-use', url: href };
  }
  return null;
}
function noteExternalResourceNetwork(status, url, type, extra = {}) {
  const key = `${status}\0${url}\0${type}\0${extra.source ?? ''}`;
  if (externalResourceLedger.has(key)) return;
  externalResourceLedger.add(key);
  network[status].push({ url, type, ...extra });
}
function finishExternalResource(element, token, outcome) {
  const state = externalResourceStates.get(element);
  if (!state || state.token !== token) return;
  if (outcome.loaded) {
    state.status = 'loaded';
    element.dispatchEvent(new window.Event('load'));
  } else if (outcome.failed) {
    state.status = 'failed';
    state.reason = outcome.reason ?? 'failed';
    element.dispatchEvent(new window.Event('error'));
  }
}
function processExternalResource(element) {
  const spec = externalResourceSpec(element);
  if (!spec) return;
  const raw = spec.url.trim();
  const prior = externalResourceStates.get(element);
  if (prior?.url === raw) return;
  const token = (prior?.token ?? 0) + 1;
  externalResourceStates.set(element, { token, url: raw, status: 'pending', reason: raw ? 'pending' : 'no-url' });
  if (!raw || raw.startsWith('#')) return;
  const type = spec.type;
  const fail = (reason, source = 'unavailable') => {
    noteExternalResourceNetwork('failed', raw, type, { source, reason });
    scheduleVirtual(() => finishExternalResource(element, token, { failed: true, reason }), 0, [], false);
  };
  const load = (source, extra = {}) => {
    noteExternalResourceNetwork('answered', raw, type, { source, ...extra });
    scheduleVirtual(() => finishExternalResource(element, token, { loaded: true }), 0, [], false);
  };
  const declaredExact = resourceEntry(raw);
  const declared = answerDeclaredResource(raw);
  if (declared.failed) return fail('declared-failure', 'declared');
  if (declared.response || declaredExact === 'loaded') return load('declared', { provenance: 'mock' });
  if (raw.startsWith('data:image/')) return load('data-url');
  const local = resolveLocal(raw, false, 'image');
  if (local) {
    try {
      const bytes = readArtifact(local);
      const contentType = servedContentType(local);
      if (!imageContentTypeAcceptedForWorker(contentType)) return fail(`local resource is served as ${contentType ?? 'no content type'}, not an image type`, 'local-file');
      return load('local-file', { file: local, bytes: bytes.length });
    } catch {
      return fail('local-file-unreadable', 'local-file');
    }
  }
  const absolute = absoluteRequestUrl(raw);
  const fact = elementRequestFacts(element, type);
  const ineligible = absolute ? ineligibleRemoteRequestReason(fact, absolute) : 'the request URL is invalid';
  if (!absolute || ineligible || !crossOriginUrl(absolute)) {
    noteExternalResourceNetwork('pending', absolute ?? raw, type, {
      source: declaredExact === 'unknown' ? 'declared-unknown' : 'unavailable',
      ...fact,
      reason: ineligible ?? (declaredExact === 'unknown' ? 'declared resource availability is unknown' : 'no recorded remote response'),
    });
    return;
  }
  const remote = remoteResourceEntry(absolute);
  if (!remote) {
    noteExternalResourceNetwork('pending', absolute, type, { source: 'unavailable', ...fact, reason: 'no recorded remote response' });
    return;
  }
  const decision = imageResponseDecision(remote, absolute, {
    initiator: type,
    mode: fact.mode,
    credentialsMode: fact.credentials,
    origin: executedOrigin(),
  });
  if (decision.outcome === 'accepted') {
    noteExternalResourceNetwork('answered', absolute, type, { source: 'remote-resource', sha256: remote.sha256, finalUrl: remote.finalUrl });
    scheduleVirtual(() => finishExternalResource(element, token, { loaded: true }), 0, [], false);
  } else if (decision.outcome === 'refused') {
    noteExternalResourceNetwork('failed', absolute, type, { source: 'remote-resource', reason: decision.reason, sha256: remote.sha256, finalUrl: remote.finalUrl });
    scheduleVirtual(() => finishExternalResource(element, token, { failed: true, reason: decision.reason }), 0, [], false);
  } else {
    noteExternalResourceNetwork('pending', absolute, type, { source: 'remote-resource', ...fact, reason: decision.reason });
  }
}
function imageContentTypeAcceptedForWorker(contentType) {
  return typeof contentType === 'string' && contentType.split(';', 1)[0].trim().toLowerCase().startsWith('image/');
}
function scanExternalResources(rootNode) {
  if (!rootNode) return;
  processExternalResource(rootNode);
  if (rootNode.querySelectorAll) for (const element of rootNode.querySelectorAll('image,use')) processExternalResource(element);
}
export function installExternalResources() {
  const externalResourceObserver = scriptObserver(window, (records) => {
    for (const record of records) {
      if (record.type === 'attributes') processExternalResource(record.target);
      for (const node of record.addedNodes ?? []) scanExternalResources(node);
    }
  });
  externalResourceObserver.observe(window.document, {
    childList: true,
    subtree: true,
    attributes: true,
    attributeFilter: ['href', 'xlink:href'],
  });
  scanExternalResources(window.document);
}
