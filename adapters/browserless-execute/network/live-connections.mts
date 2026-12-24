// WebSocket and EventSource of a page of a running local server, to that one origin only. A
// message waits in line until the document takes it: the page never runs in the middle of a drain.
import http from 'node:http';
import { servedMode } from '../host/options.mjs';
import { window } from '../host/sandbox.mjs';
import { network } from './ledger.mjs';
import { servedOrigin } from './served-origin.mts';
import { takingServerMessage } from './update-requests.mts';

type Delivery = () => void;
const waiting: Delivery[] = [];
let wake: (() => void) | null = null;
/** How many connections to the server the page has opened. */
export const connections = { opened: 0, open: 0, messages: 0 };

function deliver(delivery: Delivery) {
  waiting.push(delivery);
  wake?.();
}
/** Resolves when the server sent something. */
export function serverSpoke(): Promise<void> {
  if (waiting.length) return Promise.resolve();
  return new Promise((resolve) => {
    wake = () => { wake = null; resolve(); };
  });
}
/** Runs what the server sent so far, in order. Returns how many events that were. */
export function takeServerEvents(): number {
  const taken = waiting.splice(0);
  takingServerMessage(() => { for (const delivery of taken) delivery(); });
  return taken.length;
}

function handlerAttributes(type: any, names: string[]) {
  for (const name of names) {
    const handlers = new WeakMap<object, unknown>();
    Object.defineProperty(type.prototype, `on${name}`, {
      configurable: true, enumerable: true,
      get() { return handlers.get(this) ?? null; },
      set(value) {
        if (!handlers.has(this)) {
          this.addEventListener(name, (event: Event) => {
            const handler = handlers.get(this);
            if (typeof handler === 'function') handler.call(this, event);
          });
        }
        handlers.set(this, typeof value === 'function' ? value : null);
      },
    });
  }
}
// Bytes from the host belong to another realm: `data instanceof ArrayBuffer` has to hold in the page.
function pageBytes(data: ArrayBuffer): Uint8Array {
  const bytes = new window.Uint8Array(data.byteLength);
  bytes.set(new Uint8Array(data));
  return bytes;
}
function sameHost(url: URL) {
  const own = new URL(servedOrigin!);
  const names = new Set(['127.0.0.1', 'localhost', '[::1]']);
  return url.port === own.port && (url.hostname === own.hostname || (names.has(url.hostname) && names.has(own.hostname)));
}

export function liveConnections(PendingWebSocket: any, PendingEventSource: any) {
  if (!servedMode) return null;
  class LiveWebSocket extends window.EventTarget {
    static CONNECTING = 0; static OPEN = 1; static CLOSING = 2; static CLOSED = 3;
    readyState = 0;
    binaryType = 'blob';
    #socket!: WebSocket;
    constructor(url: string, protocols?: string | string[]) {
      super();
      const target = new URL(String(url), window.document.baseURI);
      target.protocol = target.protocol.replace('http', 'ws');
      if (!sameHost(target)) return new PendingWebSocket(url);
      target.hostname = new URL(servedOrigin!).hostname;
      connections.opened += 1;
      network.answered.push({ url: target.href, type: 'WebSocket', source: 'local-server' });
      this.#socket = new (globalThis as any).WebSocket(target.href, { protocols: protocols ?? [], headers: { origin: servedOrigin } });
      this.#socket.binaryType = 'arraybuffer';
      this.#socket.addEventListener('open', () => deliver(() => {
        this.readyState = 1;
        connections.open += 1;
        this.dispatchEvent(new window.Event('open'));
      }));
      this.#socket.addEventListener('message', ({ data }) => deliver(() => {
        connections.messages += 1;
        this.dispatchEvent(new window.MessageEvent('message', { data: this.#received(data), origin: target.origin }));
      }));
      this.#socket.addEventListener('error', () => deliver(() => this.dispatchEvent(new window.Event('error'))));
      this.#socket.addEventListener('close', ({ code, reason, wasClean }) => deliver(() => {
        if (this.readyState === 1) connections.open -= 1;
        this.readyState = 3;
        this.dispatchEvent(new window.CloseEvent('close', { code, reason, wasClean }));
      }));
    }
    /** The payload as an object of the page: text, or bytes in the form `binaryType` asks for. */
    #received(data: unknown) {
      if (typeof data === 'string') return data;
      const bytes = pageBytes(data as ArrayBuffer);
      return this.binaryType === 'arraybuffer' ? bytes.buffer : new window.Blob([bytes]);
    }
    get url() { return this.#socket.url; }
    get protocol() { return this.#socket.protocol; }
    send(data: string) { this.#socket.send(data); }
    close(code?: number, reason?: string) {
      this.readyState = 2;
      this.#socket.close(code, reason);
    }
  }
  for (const [name, value] of Object.entries({ CONNECTING: 0, OPEN: 1, CLOSING: 2, CLOSED: 3 })) {
    Object.defineProperty(LiveWebSocket.prototype, name, { value });
  }
  handlerAttributes(LiveWebSocket, ['open', 'message', 'error', 'close']);

  class LiveEventSource extends window.EventTarget {
    static CONNECTING = 0; static OPEN = 1; static CLOSED = 2;
    readyState = 0;
    url: string;
    #request!: http.ClientRequest;
    constructor(url: string) {
      super();
      const target = new URL(String(url), window.document.baseURI);
      this.url = target.href;
      if (!sameHost(target)) return new PendingEventSource(url);
      connections.opened += 1;
      network.answered.push({ url: target.href, type: 'EventSource', source: 'local-server' });
      this.#request = http.get(target, { headers: { accept: 'text/event-stream' } }, (response) => {
        deliver(() => { this.readyState = 1; connections.open += 1; this.dispatchEvent(new window.Event('open')); });
        let text = '';
        response.setEncoding('utf8');
        response.on('data', (part) => {
          text += part;
          const events = text.split(/\r?\n\r?\n/);
          text = events.pop() ?? '';
          for (const block of events) this.#dispatch(block, target.origin);
        });
      });
      this.#request.on('error', () => deliver(() => this.dispatchEvent(new window.Event('error'))));
    }
    #dispatch(block: string, origin: string) {
      let type = 'message';
      const data: string[] = [];
      for (const line of block.split(/\r?\n/)) {
        const [, field, value] = /^([^:]*):? ?(.*)$/.exec(line) ?? [];
        if (field === 'event') type = value;
        if (field === 'data') data.push(value);
      }
      if (!data.length) return;
      deliver(() => {
        connections.messages += 1;
        this.dispatchEvent(new window.MessageEvent(type, { data: data.join('\n'), origin }));
      });
    }
    close() { this.readyState = 2; this.#request.destroy(); }
  }
  handlerAttributes(LiveEventSource, ['open', 'message', 'error']);
  return { WebSocket: LiveWebSocket, EventSource: LiveEventSource };
}
