// Response objects for declared, local and recorded answers.
import { pathToFileURL } from 'node:url';
import { remoteBodyBytes } from '../remote-rules.mjs';
import { readArtifact, servedContentType } from '../host/artifacts.mjs';
import { resourceEntry } from './served-resources.mjs';

function defineResponseFacts(response, facts) {
  for (const [name, value] of Object.entries(facts)) {
    Object.defineProperty(response, name, { value, configurable: true, enumerable: true });
  }
  return response;
}
export function opaqueResponse() {
  const response = new globalThis.Response(null, { status: 200 });
  return defineResponseFacts(response, {
    type: 'opaque',
    url: '',
    status: 0,
    statusText: '',
    ok: false,
    redirected: false,
    headers: new globalThis.Headers(),
  });
}
export function remoteScriptResponse(entry, url) {
  const bytes = remoteBodyBytes(entry) ?? Buffer.alloc(0);
  const headers = {};
  if (typeof entry.contentType === 'string') headers['content-type'] = entry.contentType;
  const finalUrl = typeof entry.finalUrl === 'string' ? entry.finalUrl : url;
  const response = withResponseUrl(
    new globalThis.Response(bytes, { status: 200, headers }),
    finalUrl,
  );
  return defineResponseFacts(response, {
    type: 'cors',
    redirected: finalUrl !== url,
  });
}

export function withResponseUrl(response, url, type) {
  if (type) defineResponseFacts(response, { type });
  Object.defineProperty(response, 'url', { value: url, configurable: true, enumerable: true });
  const originalClone = response.clone.bind(response);
  Object.defineProperty(response, 'clone', {
    value: () => withResponseUrl(originalClone(), url, type),
    configurable: true,
    writable: true,
  });
  return response;
}
export function responseFor(file) {
  const bytes = readArtifact(file);
  return withResponseUrl(
    new globalThis.Response(bytes, {
      status: 200,
      headers: servedContentType(file) ? { 'content-type': servedContentType(file) } : {},
    }),
    pathToFileURL(file).href,
  );
}

export function declaredResponse(exact, urlText) {
  const body = typeof exact.body === 'string' ? exact.body : JSON.stringify(exact.body);
  return withResponseUrl(
    new globalThis.Response(body, {
      status: 200,
      headers: { 'content-type': exact.contentType ?? 'application/json' },
    }),
    urlText,
  );
}
export function answerDeclaredResource(urlText, fact = null) {
  const exact = resourceEntry(urlText, fact);
  if (exact === 'failed') return { failed: true };
  if (exact === 'unknown') return { unknown: true };
  if (exact && typeof exact === 'object' && 'body' in exact) {
    return {
      response: declaredResponse(exact, urlText),
      provenance: typeof exact.provenance === 'string' ? exact.provenance : 'mock',
    };
  }
  return {};
}
