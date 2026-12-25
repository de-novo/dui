// The facts of a request that decide whether a recorded answer may be used.
import { keepsFile } from './author-headers.mts';
import { network } from './ledger.mjs';
import { executedOrigin } from './served-resources.mjs';

// Only the presence of author headers matters for fixed-request replay.
// Normalize HeadersInit once, including tuple lists and cross-realm iterables.
// An unreadable list cannot prove an ordinary, header-free GET.
function authorHeaderFacts(input, init) {
  try {
    const override = init?.headers;
    const headers = override === undefined ? input?.headers : override;
    const names = headers == null ? [] : [...new globalThis.Headers(headers).keys()];
    return { hasAuthorHeaders: names.length > 0, headersKeepFile: names.every(keepsFile) };
  } catch {
    return { hasAuthorHeaders: true, headersKeepFile: false };
  }
}
const REQUEST_BODY_TEXT_LIMIT = 1_048_576;
export function requestBodyText(body) {
  if (body === undefined || body === null) return { status: 'absent' };
  let bytes = null;
  let text = null;
  if (typeof body === 'string') {
    bytes = Buffer.byteLength(body);
    text = body;
  } else if (body instanceof ArrayBuffer) {
    bytes = body.byteLength;
    if (bytes <= REQUEST_BODY_TEXT_LIMIT) text = new TextDecoder().decode(body);
  } else if (ArrayBuffer.isView(body)) {
    bytes = body.byteLength;
    if (bytes <= REQUEST_BODY_TEXT_LIMIT) {
      text = new TextDecoder().decode(new Uint8Array(body.buffer, body.byteOffset, body.byteLength));
    }
  } else {
    return { status: 'unsupported-body' };
  }
  if (bytes > REQUEST_BODY_TEXT_LIMIT) return { status: 'body-over-limit' };
  return { status: 'text', text };
}
function graphqlRequestEvidence(bodyEvidence) {
  if (bodyEvidence.status === 'absent') return {};
  if (bodyEvidence.status !== 'text') return { graphqlBody: bodyEvidence.status };
  let parsed;
  try {
    parsed = JSON.parse(bodyEvidence.text);
  } catch {
    return { graphqlBody: 'invalid-json' };
  }
  if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) return { graphqlBody: 'not-an-object' };
  if (!Object.prototype.hasOwnProperty.call(parsed, 'query')) return { graphqlBody: 'query-missing' };
  if (typeof parsed.query !== 'string') return { graphqlBody: 'query-not-a-string' };
  let operationName = null;
  if (Object.prototype.hasOwnProperty.call(parsed, 'operationName') && parsed.operationName !== null) {
    if (typeof parsed.operationName !== 'string') return { graphqlBody: 'operationName-not-a-string' };
    operationName = parsed.operationName;
  }
  for (const optional of ['variables', 'extensions']) {
    if (!Object.prototype.hasOwnProperty.call(parsed, optional) || parsed[optional] === null) continue;
    const value = parsed[optional];
    if (!value || typeof value !== 'object' || Array.isArray(value)) return { graphqlBody: `${optional}-not-an-object` };
  }
  return { graphql: { query: parsed.query, operationName } };
}
// GraphQL over HTTP carries the document in the URL query string of a GET
// request, never in a body. `variables` and `extensions` are JSON-encoded there.
function graphqlUrlEvidence(urlText) {
  let url;
  try {
    url = new URL(urlText);
  } catch {
    return {};
  }
  if (!url.searchParams.has('query')) return {};
  for (const name of ['query', 'operationName', 'variables', 'extensions']) {
    if (url.searchParams.getAll(name).length > 1) return { graphqlBody: `duplicate-${name}-parameter` };
  }
  for (const optional of ['variables', 'extensions']) {
    const encoded = url.searchParams.get(optional);
    if (encoded === null || encoded === '') continue;
    let value;
    try {
      value = JSON.parse(encoded);
    } catch {
      return { graphqlBody: `${optional}-not-json` };
    }
    if (!value || typeof value !== 'object' || Array.isArray(value)) return { graphqlBody: `${optional}-not-an-object` };
  }
  const operationName = url.searchParams.get('operationName');
  return {
    graphql: {
      query: url.searchParams.get('query') ?? '',
      operationName: operationName || null,
    },
  };
}
export function graphqlEvidenceFor(method, urlText, bodyEvidence) {
  if (method === 'GET') return graphqlUrlEvidence(urlText);
  return graphqlRequestEvidence(bodyEvidence);
}
export async function fetchRequestFacts(input, init, urlText) {
  const hasOwnBody = init && Object.prototype.hasOwnProperty.call(init, 'body');
  let body = hasOwnBody ? init.body : input?.body;
  let bodyEvidence = requestBodyText(body);
  if (bodyEvidence.status === 'unsupported-body' && !hasOwnBody && typeof input?.clone === 'function') {
    try {
      body = await input.clone().text();
      bodyEvidence = requestBodyText(body);
    } catch {
      bodyEvidence = { status: 'unsupported-body' };
    }
  }
  const method = String(init?.method ?? input?.method ?? 'GET').toUpperCase();
  const mode = String(init?.mode ?? input?.mode ?? 'cors');
  const credentials = String(init?.credentials ?? input?.credentials ?? 'same-origin');
  return {
    method,
    mode,
    credentials,
    ...authorHeaderFacts(input, init),
    hasBody: body !== undefined && body !== null,
    explicitCredentials: credentials === 'include',
    ...graphqlEvidenceFor(method, urlText, bodyEvidence),
  };
}
export function elementRequestFacts(element, initiator) {
  const crossorigin = element.getAttribute?.('crossorigin');
  if (crossorigin !== null && crossorigin !== undefined) {
    const useCredentials = crossorigin.toLowerCase() === 'use-credentials';
    return {
      initiator,
      method: 'GET',
      mode: 'cors',
      credentials: useCredentials ? 'include' : 'same-origin',
      headers: [],
      hasBody: false,
      explicitCredentials: useCredentials,
    };
  }
  return {
    initiator,
    method: 'GET',
    mode: 'no-cors',
    credentials: 'include',
    headers: [],
    hasBody: false,
    explicitCredentials: false,
  };
}
// Never resolve embedded credentials to a public file or copy them to the
// request ledger. A failed request has no candidate for the host to replay.
export function credentialedRequest(type, absolute) {
  const url = new URL(absolute);
  if (!url.username && !url.password) return false;
  network.failed.push({ type, url: url.origin, reason: 'URL credentials are unsupported' });
  return true;
}
// A static build hands out the same file for every GET whose headers ask for no other bytes.
export function readsWholeFile(fact) {
  return incompatibleRequestReason(fact.headersKeepFile ? { ...fact, hasAuthorHeaders: false } : fact) === null;
}
export function incompatibleRequestReason(fact) {
  if (fact.method !== 'GET') return 'the request method is not GET';
  if (fact.hasBody) return 'the request carries a body';
  if (fact.hasAuthorHeaders) return 'the request sets author headers or its headers could not be read';
  return null;
}
export function ineligibleRemoteRequestReason(fact, urlText) {
  let url;
  try { url = new URL(urlText); } catch { return 'the request URL is invalid'; }
  if (url.protocol !== 'http:' && url.protocol !== 'https:') return 'the request URL is not http(s)';
  const incompatible = incompatibleRequestReason(fact);
  if (incompatible) return incompatible;
  if (url.origin === executedOrigin()) return 'the request is same-origin to the executed document';
  if (fact.credentials === 'include' && fact.explicitCredentials !== false) return 'the request would carry credentials';
  return null;
}

export function pendingRemoteRequest(type, url, fact, reason) {
  const entry = {
    url,
    type,
    method: fact.method,
    mode: fact.mode,
    credentials: fact.credentials,
    hasAuthorHeaders: fact.hasAuthorHeaders,
    hasBody: fact.hasBody,
    explicitCredentials: fact.explicitCredentials,
    init: { method: fact.method },
    ...(fact.graphql ? { graphql: fact.graphql } : {}),
    ...(fact.graphqlBody ? { graphqlBody: fact.graphqlBody } : {}),
    ...(reason ? { reason } : {}),
  };
  network.pending.push(entry);
  return entry;
}
