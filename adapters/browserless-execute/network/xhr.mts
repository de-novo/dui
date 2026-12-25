// XMLHttpRequest, as the standard describes it (https://xhr.spec.whatwg.org/), over the answers of
// the selected state and the build. A request that nothing answers stays in flight.
import { define, window } from "../host/sandbox.mjs";
import { keepsFile } from "./author-headers.mts";
import type { AnswerParts } from "./declared-answer.mts";
import { handlerAttributes } from "./handler-attributes.mts";
import type { NetworkFact } from "./ledger.mjs";
import { graphqlEvidenceFor, requestBodyText, type RequestFacts } from "./request-facts.mjs";
import { absoluteRequestUrl } from "./served-resources.mjs";
import { abortWaiting } from "./waiting-request.mts";
import { answerRequest } from "./xhr-answer.mts";
import { decodeText, finalMime, parseMime, responseObject } from "./xhr-body.mts";
import { createUpload, fireProgress, XhrEventTarget, XhrUpload } from "./xhr-events.mts";
import { checkedHeader, checkedMethod } from "./xhr-request.mts";

const { DOMException, Event } = window;

const STATES = { UNSENT: 0, OPENED: 1, HEADERS_RECEIVED: 2, LOADING: 3, DONE: 4 } as const;
const { UNSENT, OPENED, HEADERS_RECEIVED, LOADING, DONE } = STATES;
const RESPONSE_TYPES = ["", "arraybuffer", "blob", "document", "json", "text"];

const invalidState = (message: string) => new DOMException(message, "InvalidStateError");
const invalidAccess = (message: string) => new DOMException(message, "InvalidAccessError");

type Opened = { method: string; url: string; sync: boolean; headers: string[] };
type Received = { parts: AnswerParts; url: string };

class DocumentXMLHttpRequest extends XhrEventTarget {
  readonly #upload = createUpload();
  #state = UNSENT as number;
  #opened: Opened | null = null;
  #sent = false;
  #waiting: NetworkFact | null = null;
  #uploadedBytes: number | null = null;
  // Null for a network error too.
  #received: Received | null = null;
  #object: { value: unknown } | null = null;
  #override: string | null = null;
  #responseType = "";
  #timeout = 0;
  #withCredentials = false;

  get readyState() {
    return this.#state;
  }
  get upload() {
    return this.#upload;
  }
  get timeout() {
    return this.#timeout;
  }
  // The limit never passes: an answer arrives at once, and without one the page is shown waiting.
  set timeout(milliseconds: number) {
    if (this.#opened?.sync) throw invalidAccess("A synchronous request has no timeout.");
    this.#timeout = milliseconds >>> 0;
  }
  get withCredentials() {
    return this.#withCredentials;
  }
  set withCredentials(value: boolean) {
    if (this.#state > OPENED || this.#sent) throw invalidState("The request is already sent.");
    this.#withCredentials = Boolean(value);
  }

  open(method: string, url: string, async = true) {
    const name = checkedMethod(method);
    const absolute = absoluteRequestUrl(String(url));
    if (!absolute) throw new DOMException(`"${url}" is no address`, "SyntaxError");
    if (!async && (this.#timeout !== 0 || this.#responseType !== "")) {
      throw invalidAccess("A synchronous request has no timeout and no response type.");
    }
    this.#stopWaiting();
    this.#sent = false;
    this.#uploadedBytes = null;
    this.#opened = { method: name, url: absolute, sync: !async, headers: [] };
    this.#received = null;
    this.#object = null;
    if (this.#state !== OPENED) this.#enter(OPENED);
  }

  setRequestHeader(name: string, value: string) {
    const opened = this.#unsent();
    if (checkedHeader(name, value)) opened.headers.push(String(name));
  }

  send(body: unknown = null) {
    const opened = this.#unsent();
    const sentBody = opened.method === "GET" || opened.method === "HEAD" ? null : (body ?? null);
    this.#sent = true;
    const answer = () => answerRequest(opened.url, this.#facts(opened, sentBody));
    if (opened.sync) {
      const found = answer();
      if (found.kind !== "answer") {
        this.#fail(null);
        throw new DOMException("A network error occurred.", "NetworkError");
      }
      this.#received = found;
      this.#finish(found.parts, opened);
      return;
    }
    this.#uploadedBytes = sentBody === null ? null : bodyLength(sentBody);
    fireProgress(this, "loadstart");
    if (this.#uploadedBytes !== null) {
      fireProgress(this.#upload, "loadstart", 0, this.#uploadedBytes);
    }
    // A handler of these events may have aborted the request, or opened another one.
    if (this.#opened !== opened || !this.#sent) return;
    const found = answer();
    if (found.kind === "waiting") {
      this.#waiting = found.entry;
      return;
    }
    queueMicrotask(() => {
      if (this.#opened !== opened || !this.#sent) return;
      if (found.kind === "answer") this.#receive(found, opened);
      else this.#fail("error");
    });
  }

  abort() {
    this.#stopWaiting();
    if ((this.#state === OPENED && this.#sent) || this.#between(HEADERS_RECEIVED, LOADING)) {
      this.#fail("abort");
    }
    if (this.#state === DONE) {
      this.#state = UNSENT;
      this.#received = null;
      this.#object = null;
    }
  }

  get status() {
    return this.#received?.parts.status ?? 0;
  }
  get statusText() {
    return this.#received?.parts.statusText ?? "";
  }
  get responseURL() {
    return this.#received?.url ?? "";
  }
  getResponseHeader(name: string) {
    try {
      return this.#received?.parts.headers.get(String(name)) ?? null;
    } catch {
      return null;
    }
  }
  getAllResponseHeaders() {
    const headers = [...(this.#received?.parts.headers ?? [])];
    return headers.map(([name, value]) => `${name}: ${value}\r\n`).join("");
  }
  overrideMimeType(type: string) {
    if (this.#state >= LOADING) throw invalidState("The response has already arrived.");
    this.#override = parseMime(String(type)) ? String(type) : "application/octet-stream";
  }

  get responseType() {
    return this.#responseType;
  }
  set responseType(value: string) {
    if (this.#state >= LOADING) throw invalidState("The response has already arrived.");
    if (this.#opened?.sync) throw invalidAccess("A synchronous request has no response type.");
    if (RESPONSE_TYPES.includes(String(value))) this.#responseType = String(value);
  }
  get responseText() {
    if (this.#responseType !== "" && this.#responseType !== "text") {
      throw invalidState("The response is not text.");
    }
    return this.#text();
  }
  get response() {
    if (this.#responseType === "" || this.#responseType === "text") return this.#text();
    return this.#objectOf(this.#responseType);
  }
  get responseXML() {
    if (this.#responseType !== "" && this.#responseType !== "document") {
      throw invalidState("The response is not a document.");
    }
    if (this.#responseType === "" && this.#mime().isHTML()) return null;
    return this.#objectOf("document");
  }

  #between(first: number, last: number) {
    return this.#state >= first && this.#state <= last;
  }
  #mime() {
    return finalMime(this.getResponseHeader("content-type"), this.#override);
  }
  #text() {
    const body = this.#received?.parts.body;
    return this.#state >= LOADING && body ? decodeText(body, this.#mime()) : "";
  }
  #objectOf(type: string) {
    if (this.#state !== DONE || !this.#received) return null;
    this.#object ??= { value: responseObject(type, this.#received.parts.body, this.#mime()) };
    return this.#object.value;
  }

  #unsent(): Opened {
    if (this.#state !== OPENED || this.#sent || !this.#opened) {
      throw invalidState("The request must be opened and not sent yet.");
    }
    return this.#opened;
  }
  #facts({ method, url, headers }: Opened, body: unknown): RequestFacts {
    return {
      method,
      mode: "cors",
      credentials: this.#withCredentials ? "include" : "same-origin",
      hasAuthorHeaders: headers.length > 0,
      headersKeepFile: headers.every(keepsFile),
      hasBody: body !== null,
      explicitCredentials: this.#withCredentials,
      ...graphqlEvidenceFor(method, url, requestBodyText(body)),
    };
  }
  #enter(state: number) {
    this.#state = state;
    this.dispatchEvent(new Event("readystatechange"));
  }
  #stopWaiting() {
    if (this.#waiting) abortWaiting(this.#waiting);
    this.#waiting = null;
  }

  #receive(answer: Received, opened: Opened) {
    if (this.#uploadedBytes !== null) {
      const bytes = this.#uploadedBytes;
      this.#uploadedBytes = null;
      for (const type of ["progress", "load", "loadend"] as const) {
        fireProgress(this.#upload, type, bytes, bytes);
      }
    }
    this.#received = answer;
    this.#enter(HEADERS_RECEIVED);
    if (this.#opened !== opened || this.#state !== HEADERS_RECEIVED) return;
    if (answer.parts.body?.byteLength) this.#enter(LOADING);
    if (this.#opened !== opened || !this.#between(HEADERS_RECEIVED, LOADING)) return;
    this.#finish(answer.parts, opened);
  }
  #finish({ body, headers }: AnswerParts, opened: Opened) {
    const loaded = body?.byteLength ?? 0;
    const total = Number(headers.get("content-length")) || 0;
    if (!opened.sync) fireProgress(this, "progress", loaded, total);
    if (this.#opened !== opened || !this.#sent) return;
    this.#sent = false;
    this.#enter(DONE);
    if (this.#opened !== opened || this.#state !== DONE) return;
    fireProgress(this, "load", loaded, total);
    fireProgress(this, "loadend", loaded, total);
  }
  /** The request error steps. A synchronous request fires no event. */
  #fail(event: "abort" | "error" | null) {
    this.#sent = false;
    this.#received = null;
    this.#object = null;
    if (event === null) {
      this.#state = DONE;
      return;
    }
    this.#enter(DONE);
    if (this.#uploadedBytes !== null) {
      this.#uploadedBytes = null;
      fireProgress(this.#upload, event);
      fireProgress(this.#upload, "loadend");
    }
    fireProgress(this, event);
    fireProgress(this, "loadend");
  }
}
handlerAttributes(DocumentXMLHttpRequest.prototype, ["readystatechange"]);
for (const holder of [DocumentXMLHttpRequest, DocumentXMLHttpRequest.prototype]) {
  for (const [name, value] of Object.entries(STATES)) {
    Object.defineProperty(holder, name, { value, enumerable: true });
  }
}

function bodyLength(body: unknown): number {
  if (typeof body === "string") return new TextEncoder().encode(body).byteLength;
  const { byteLength, size } = body as { byteLength?: number; size?: number };
  return byteLength ?? size ?? 0;
}

export function installXhr() {
  const interfaces = {
    XMLHttpRequestEventTarget: XhrEventTarget,
    XMLHttpRequestUpload: XhrUpload,
    XMLHttpRequest: DocumentXMLHttpRequest,
  };
  for (const [name, type] of Object.entries(interfaces)) {
    Object.defineProperty(type.prototype, Symbol.toStringTag, { value: name, configurable: true });
    define(name, type);
  }
}
