// The controlled fetch.
import { statSync } from 'node:fs';
import parseDataUrl from 'data-urls';
import { corsDecision } from '../remote-rules.mjs';
import { state } from '../host/artifacts.mjs';
import { servedMode } from '../host/options.mjs';
import { define } from '../host/sandbox.mjs';
import { network } from './ledger.mjs';
import {
  credentialedRequest, fetchRequestFacts, incompatibleRequestReason, ineligibleRemoteRequestReason,
  pendingRemoteRequest,
} from './request-facts.mjs';
import {
  answerDeclaredResource, declaredResponse, opaqueResponse, remoteScriptResponse, responseFor,
  withResponseUrl,
} from './responses.mjs';
import {
  absoluteRequestUrl, crossOriginUrl, executedOrigin, remoteResourceEntry, resolveLocal,
} from './served-resources.mjs';
import { updateAnswer } from './update-requests.mts';

// A static build serves same-origin files. withCredentials does not change
// that request. Never use a directory, or count a failed read as an answer. A running server
// is never asked: the page's own request has no destination that says what it loads, and the
// server may pass it on to a real backend.
export function localRequestFile(absolute, fact) {
  if (servedMode || incompatibleRequestReason(fact)) return null;
  try {
    const file = resolveLocal(absolute);
    return file && statSync(file).isFile() ? file : null;
  } catch {
    return null;
  }
}

// These bytes travel in the request itself. Keep them inside the worker,
// including on failure, and never enqueue a payload as a remote candidate.
let inlineFetchBytes = 0;
function inlineFetch(absolute, input, init, facts) {
  const record = { url: 'data:', type: 'fetch', source: 'inline' };
  const fail = (reason) => {
    network.failed.push({ ...record, reason });
    throw new TypeError(reason);
  };
  const pending = (reason) => {
    network.pending.push({ ...record, reason });
    return new Promise(() => {});
  };
  const signal = init?.signal ?? input?.signal;
  if (signal?.aborted) {
    network.failed.push({ ...record, reason: 'aborted' });
    throw signal.reason;
  }
  if (facts.method !== 'GET' || facts.hasBody || (init?.integrity ?? input?.integrity)) {
    return pending('unsupported inline request');
  }
  const bytes = Buffer.byteLength(absolute);
  if (bytes > 1_048_576 || inlineFetchBytes + bytes > 8_388_608) {
    return pending('inline request byte limit');
  }
  inlineFetchBytes += bytes;
  const resources = state.environment?.resources ?? state.resources ?? {};
  const exact = Object.hasOwn(resources, absolute) ? resources[absolute] : undefined;
  if (exact === 'failed') return fail('declared inline resource failure');
  if (exact === 'unknown') return pending('declared inline resource unknown');
  if (exact && typeof exact === 'object' && 'body' in exact) {
    const response = declaredResponse(exact, absolute);
    network.answered.push({ ...record, source: 'declared', provenance: 'mock' });
    return response;
  }
  const data = parseDataUrl(absolute);
  if (!data) return fail('invalid data URL');
  const response = new globalThis.Response(data.body, {
    statusText: 'OK', headers: { 'content-type': data.mimeType.toString() },
  });
  network.answered.push({ ...record, bytes: data.body.byteLength });
  return withResponseUrl(response, absolute, 'basic');
}
async function controlledFetch(input, init = {}) {
  const urlText = typeof input === 'string' ? input : input?.url ?? String(input);
  const absolute = absoluteRequestUrl(urlText);
  if (!absolute) throw new TypeError('fetch URL cannot be parsed');
  if (credentialedRequest('fetch', absolute)) throw new TypeError('fetch URL contains credentials');
  const fact = await fetchRequestFacts(input, init, absolute);
  if (absolute.startsWith('data:')) return inlineFetch(absolute, input, init, fact);
  const declared = answerDeclaredResource(absolute, fact);
  if (declared.response) {
    network.answered.push({ url: absolute, type: 'fetch', source: 'declared', provenance: declared.provenance });
    return declared.response;
  }
  const known = declared.failed || declared.unknown;
  const update = known ? null : updateAnswer(absolute, fact, init?.headers ?? input?.headers);
  if (update) {
    const response = await update;
    network.answered.push({ url: absolute, type: 'fetch', source: 'local-server', status: response.status });
    return withResponseUrl(response, response.url, 'basic');
  }
  const local = localRequestFile(absolute, fact);
  if (local) {
    const response = responseFor(local);
    network.answered.push({ url: absolute, type: 'fetch', source: 'local-file', file: local });
    return response;
  }
  if (declared.failed) {
    network.failed.push({ url: absolute, type: 'fetch', source: 'declared' });
    throw new TypeError('fetch failed (declared resource failure)');
  }
  const ineligible = ineligibleRemoteRequestReason(fact, absolute);
  if (ineligible) {
    pendingRemoteRequest('fetch', absolute, fact, ineligible);
    return new Promise(() => {});
  }
  if (fact.mode === 'same-origin' && crossOriginUrl(absolute)) {
    const reason = `fetch ${absolute} is cross-origin while its request mode is same-origin; a browser rejects it with a network error`;
    network.failed.push({ url: absolute, type: 'fetch', source: 'remote-resource', reason });
    throw new TypeError(reason);
  }
  const remote = remoteResourceEntry(absolute);
  if (remote) {
    const decision = corsDecision(remote, absolute, {
      initiator: 'fetch',
      mode: fact.mode,
      credentialsMode: fact.credentials,
      origin: executedOrigin(),
    });
    if (decision.outcome === 'accepted') {
      network.answered.push({ url: absolute, type: 'fetch', source: 'remote-resource', sha256: remote.sha256, finalUrl: remote.finalUrl });
      return remoteScriptResponse(remote, absolute);
    }
    if (decision.outcome === 'opaque') {
      network.answered.push({ url: absolute, type: 'fetch', source: 'remote-resource', sha256: remote.sha256, opaque: true });
      return opaqueResponse();
    }
    if (decision.outcome === 'refused') {
      network.failed.push({ url: absolute, type: 'fetch', source: 'remote-resource', reason: decision.reason, sha256: remote.sha256, finalUrl: remote.finalUrl });
      throw new TypeError(decision.reason);
    }
    pendingRemoteRequest('fetch', absolute, fact, decision.reason);
    return new Promise(() => {});
  }
  pendingRemoteRequest('fetch', absolute, fact, 'no recorded remote response');
  return new Promise(() => {});
}
export function installFetch() {
  define('fetch', controlledFetch);
}
