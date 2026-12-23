// XMLHttpRequest over the controlled fetch.
import { corsDecision, remoteBodyBytes } from '../remote-rules.mjs';
import { readArtifact, servedContentType } from '../host/artifacts.mjs';
import { define, window } from '../host/sandbox.mjs';
import { localRequestFile } from './fetch.mjs';
import { network } from './ledger.mjs';
import {
  credentialedRequest, graphqlEvidenceFor, ineligibleRemoteRequestReason, pendingRemoteRequest,
  requestBodyText,
} from './request-facts.mjs';
import { answerDeclaredResource } from './responses.mjs';
import { absoluteRequestUrl, executedOrigin, remoteResourceEntry } from './served-resources.mjs';

export function installXhr() {
  if (typeof window.EventTarget !== 'undefined') {
    const { Blob: XhrBlob, Uint8Array: XhrBytes, DOMException: XhrError } = window;
    const parseResponseJson = window.JSON.parse;
    class ControlledXHR extends window.EventTarget {
      #text = '';
      #hasAuthorHeaders = false;
      get responseText() {
        if (this.responseType !== '' && this.responseType !== 'text') {
          throw new XhrError('The response is not text.', 'InvalidStateError');
        }
        return this.#text;
      }
      constructor() {
        super();
        this.readyState = 0;
        this.status = 0;
        this.statusText = '';
        this.response = null;
        this.responseType = '';
        this.timeout = 0;
        this.withCredentials = false;
        this.onload = null;
        this.onerror = null;
        this.onreadystatechange = null;
        this.upload = new window.EventTarget();
      }
      open(method, url) {
        this.response = null;
        this.#text = '';
        this.#hasAuthorHeaders = false;
        this.__duiMethod = String(method ?? 'GET');
        this.__duiUrl = String(url);
        this.readyState = 1;
      }
      setRequestHeader(name, value) {
        String(name);
        String(value);
        this.#hasAuthorHeaders = true;
      }
      getAllResponseHeaders() { return this.__duiContentType ? `content-type: ${this.__duiContentType}\r\n` : ''; }
      getResponseHeader(name) { return String(name).toLowerCase() === 'content-type' ? (this.__duiContentType ?? null) : null; }
      __dispatch(type) {
        const event = new window.Event(type);
        this.dispatchEvent(event);
        const handler = this[`on${type}`];
        if (typeof handler === 'function') handler.call(this, event);
      }
      #complete(bytes, contentType) {
        this.readyState = 4;
        this.status = 200;
        // Copy only the visible bytes into the document realm. A file or
        // cached response can be a short view over a larger Node buffer.
        if (this.responseType === 'arraybuffer') {
          this.response = new XhrBytes(bytes).buffer;
        } else if (this.responseType === 'blob') {
          this.response = new XhrBlob([new XhrBytes(bytes)], { type: contentType ?? '' });
        } else {
          const text = new TextDecoder().decode(bytes);
          if (this.responseType === 'json') {
            try {
              this.response = parseResponseJson(text);
            } catch {
              this.response = null;
            }
          } else {
            this.#text = text;
            this.response = text;
          }
        }
        this.__duiContentType = contentType;
        this.__dispatch('readystatechange');
        this.__dispatch('load');
      }
      send(body = null) {
        const urlText = this.__duiUrl ?? '';
        const absolute = absoluteRequestUrl(urlText);
        if (!absolute || credentialedRequest('XMLHttpRequest', absolute)) {
          queueMicrotask(() => this.__dispatch('error'));
          return;
        }
        const fact = {
          method: String(this.__duiMethod ?? 'GET').toUpperCase(),
          mode: 'cors',
          credentials: this.withCredentials ? 'include' : 'same-origin',
          hasAuthorHeaders: this.#hasAuthorHeaders,
          hasBody: body !== null && body !== undefined,
          explicitCredentials: this.withCredentials === true,
          ...graphqlEvidenceFor(String(this.__duiMethod ?? 'GET').toUpperCase(), absolute, requestBodyText(body)),
        };
        const declared = answerDeclaredResource(absolute, fact);
        if (declared.response) {
          network.answered.push({ url: absolute, type: 'XMLHttpRequest', source: 'declared', provenance: declared.provenance });
          queueMicrotask(async () => this.#complete(new Uint8Array(await declared.response.arrayBuffer()), declared.response.headers.get('content-type')));
          return;
        }
        const local = localRequestFile(absolute, fact);
        if (local) {
          const bytes = readArtifact(local);
          network.answered.push({ url: absolute, type: 'XMLHttpRequest', source: 'local-file', file: local });
          queueMicrotask(() => this.#complete(bytes, servedContentType(local)));
          return;
        }
        if (declared.failed) {
          network.failed.push({ url: absolute, type: 'XMLHttpRequest', source: 'declared' });
          queueMicrotask(() => this.__dispatch('error'));
          return;
        }
        const ineligible = ineligibleRemoteRequestReason(fact, absolute);
        if (ineligible) {
          pendingRemoteRequest('XMLHttpRequest', absolute, fact, ineligible);
          return;
        }
        const remote = remoteResourceEntry(absolute);
        if (remote) {
          const decision = corsDecision(remote, absolute, {
            initiator: 'XMLHttpRequest',
            mode: 'cors',
            credentialsMode: fact.credentials,
            origin: executedOrigin(),
          });
          if (decision.outcome === 'accepted') {
            const bytes = remoteBodyBytes(remote) ?? Buffer.alloc(0);
            network.answered.push({ url: absolute, type: 'XMLHttpRequest', source: 'remote-resource', sha256: remote.sha256, finalUrl: remote.finalUrl });
            queueMicrotask(() => this.#complete(bytes, remote.contentType));
            return;
          }
          if (decision.outcome === 'refused') {
            network.failed.push({ url: absolute, type: 'XMLHttpRequest', source: 'remote-resource', reason: decision.reason, sha256: remote.sha256, finalUrl: remote.finalUrl });
            queueMicrotask(() => this.__dispatch('error'));
            return;
          }
          pendingRemoteRequest('XMLHttpRequest', absolute, fact, decision.reason);
          return;
        }
        pendingRemoteRequest('XMLHttpRequest', absolute, fact, 'no recorded remote response');
      }
      abort() {}
    }
    define('XMLHttpRequest', ControlledXHR);
  }
}
