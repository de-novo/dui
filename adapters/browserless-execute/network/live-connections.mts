// WebSocket and EventSource of a page of a running local server, to that one origin only. A
// message waits in line until the document takes it: the page never runs in the middle of a drain.
import http from "node:http";
import { setImmediate as nextTurn, setTimeout as nextTask } from "node:timers/promises";
import { sha256Hex } from "../host/digest.mjs";
import { followMode, servedMode } from "../host/options.mts";
import { window } from "../host/sandbox.mjs";
import { wallClockNow } from "../host/wall-clock.mts";
import { noteServerWords } from "../run/server-words.mts";
import { noteUpdateClient } from "../run/update-client.mts";
import { EventStreamParser, type StreamEvent } from "./event-stream.mts";
import { network } from "./ledger.mts";
import { signInAttempt } from "./sign-in-attempt.mts";
import { pinLocalhost, sameAddress } from "./served-address.mts";
import { servedOrigin } from "./served-origin.mts";
import { rules } from "../worker-rules.mts";
import { takingServerEvent } from "./update-requests.mts";

// How long a browser waits before it connects to a stream again, unless the stream says it.
const RECONNECTION_MS = 3000;

type Delivery = () => void;
const waiting: { delivery: Delivery; message: boolean }[] = [];
let wake: (() => void) | null = null;
/** Connections that the server has not answered yet, and when it was heard last. */
const unanswered = new Set<string>();
let latest = "";
let lastWord = 0;
/** Counts one connection until its first answer, whatever that is. */
function awaitAnswer(url: string): () => void {
  const connection = `${connections.opened} ${url}`;
  unanswered.add(connection);
  latest = connection;
  return () => unanswered.delete(connection);
}
/** The address of a connection that has no answer yet, or whose messages the page has not got. */
export function awaitedConnection(): string | null {
  const [connection] = unanswered;
  const found = connection ?? (hasQueuedMessage() ? latest : null);
  return found && found.slice(found.indexOf(" ") + 1);
}
/** How many connections to the server the page has opened. */
export const connections = { opened: 0, open: 0, messages: 0 };
let lost = false;
/** Whether the server, not the page, ended the last open connection. */
export function serverLost(): boolean {
  return lost && connections.open === 0;
}
/** An open connection ended. */
function ended(byPage: boolean) {
  connections.open -= 1;
  if (!byPage) lost = true;
}

/** `said` is what a message of the server contains. */
function deliver(delivery: Delivery, said?: string | ArrayBuffer) {
  const message = said !== undefined;
  waiting.push({ delivery, message });
  lastWord = wallClockNow();
  // The host alone sees arrival. Rust pairs these receipts with the next batch's "heard", and finds
  // out what the server says once more. A long message or one of bytes counts as a whole.
  if (message && followMode) {
    const isShort = typeof said === "string" && said.length <= 65536;
    const word = isShort ? said : sha256Hex(typeof said === "string" ? said : new Uint8Array(said));
    process.stdout.write(`${JSON.stringify({ follow: "queued", word })}\n`);
  }
  wake?.();
}
/** Only this host can tell whether a received message still awaits its handler. */
export function hasQueuedMessage(): boolean {
  return waiting.some(({ message }) => message);
}
/** Whether the page has something of its connections to take in. */
export const hasEvents = () => waiting.length > 0;
/** Resolves when the server sent something. */
export function serverSpoke(): Promise<void> {
  if (waiting.length) return Promise.resolve();
  return new Promise((resolve) => {
    wake = () => {
      wake = null;
      resolve();
    };
  });
}
/** Whether the server has something for a page that opens, for which it may have to wait. */
export async function serverGreets(waited: number, batches: number): Promise<boolean> {
  const silent = wallClockNow() - lastWord;
  const listens = connections.open > 0;
  const patience = rules.dui_follow_patience(unanswered.size > 0, listens, silent, waited, batches);
  if (patience < 0) return false;
  // What has arrived gets its turn before the time is up.
  if (patience > 0) {
    const heard = new AbortController();
    const silence = nextTask(patience, undefined, { signal: heard.signal }).catch(() => {});
    await Promise.race([serverSpoke(), silence]);
    heard.abort();
  }
  await nextTurn();
  return waiting.length > 0;
}
/** Runs what the server sent so far, in order. Returns how many events that were. */
export async function takeServerEvents(): Promise<number> {
  const taken = waiting.splice(0);
  for (const { delivery, message } of taken) await takingServerEvent(delivery, message);
  return taken.length;
}

function handlerAttributes(type: any, names: string[]) {
  for (const name of names) {
    const handlers = new WeakMap<object, unknown>();
    Object.defineProperty(type.prototype, `on${name}`, {
      configurable: true,
      enumerable: true,
      get() {
        return handlers.get(this) ?? null;
      },
      set(value) {
        if (!handlers.has(this)) {
          this.addEventListener(name, (event: Event) => {
            const handler = handlers.get(this);
            if (typeof handler === "function") handler.call(this, event);
          });
        }
        handlers.set(this, typeof value === "function" ? value : null);
      },
    });
  }
}
// Bytes from the host belong to another realm: `data instanceof ArrayBuffer` has to hold in the page.
function pageBytes(data: ArrayBuffer): Uint8Array<ArrayBuffer> {
  const bytes = new window.Uint8Array(data.byteLength);
  bytes.set(new Uint8Array(data));
  return bytes;
}
function isOwnServer(url: URL) {
  const own = new URL(servedOrigin!);
  return url.port === own.port && sameAddress(url.hostname, own.hostname);
}

export function liveConnections(PendingWebSocket: any, PendingEventSource: any) {
  if (!servedMode) return null;
  pinLocalhost();
  class LiveWebSocket extends window.EventTarget {
    static CONNECTING = 0;
    static OPEN = 1;
    static CLOSING = 2;
    static CLOSED = 3;
    readyState = 0;
    binaryType = "blob";
    #socket!: WebSocket;
    /** Among the open connections. */
    #counted = false;
    /** Who ended the connection first: a page often closes what has failed already. */
    #endedBy: "page" | "server" | null = null;
    constructor(url: string, protocols?: string | string[]) {
      super();
      const target = new URL(String(url), window.document.baseURI);
      target.protocol = target.protocol.replace("http", "ws");
      if (!isOwnServer(target) || signInAttempt.running) return new PendingWebSocket(url);
      connections.opened += 1;
      noteUpdateClient();
      network.answered.push({ url: target.href, type: "WebSocket", source: "local-server" });
      this.#socket = new (globalThis as any).WebSocket(target.href, {
        protocols: protocols ?? [],
        headers: { origin: servedOrigin },
      });
      this.#socket.binaryType = "arraybuffer";
      const answered = awaitAnswer(target.href);
      for (const name of ["open", "error", "close"]) this.#socket.addEventListener(name, answered);
      this.#socket.addEventListener("open", () =>
        deliver(() => {
          this.readyState = 1;
          this.#counted = true;
          connections.open += 1;
          this.dispatchEvent(new window.Event("open"));
        }),
      );
      this.#socket.addEventListener("message", ({ data }) =>
        deliver(() => {
          connections.messages += 1;
          noteServerWords(data);
          this.dispatchEvent(
            new window.MessageEvent("message", {
              data: this.#received(data),
              origin: target.origin,
            }),
          );
        }, data),
      );
      this.#socket.addEventListener("error", () => {
        this.#endedBy ??= "server";
        deliver(() => this.dispatchEvent(new window.Event("error")));
        // Node 22 says no more of a connection that never opened. A browser closes it (WebSockets §3).
        if (!this.#counted) this.#closed({ code: 1006, reason: "", wasClean: false });
      });
      this.#socket.addEventListener("close", (event) => this.#closed(event));
    }
    /** The connection ended: the page is told once. */
    #closed({ code, reason, wasClean }: { code: number; reason: string; wasClean: boolean }) {
      this.#endedBy ??= "server";
      deliver(() => {
        if (this.readyState === 3) return;
        if (this.#counted) ended(this.#endedBy === "page");
        this.#counted = false;
        this.readyState = 3;
        this.dispatchEvent(new window.CloseEvent("close", { code, reason, wasClean }));
      });
    }
    /** The payload as an object of the page: text, or bytes in the form `binaryType` asks for. */
    #received(data: unknown) {
      if (typeof data === "string") return data;
      const bytes = pageBytes(data as ArrayBuffer);
      return this.binaryType === "arraybuffer" ? bytes.buffer : new window.Blob([bytes]);
    }
    get url() {
      return this.#socket.url;
    }
    get protocol() {
      return this.#socket.protocol;
    }
    send(data: string) {
      if (signInAttempt.running) {
        network.pending.push({ url: this.url, type: "WebSocket" });
        return;
      }
      this.#socket.send(data);
    }
    close(code?: number, reason?: string) {
      this.#endedBy ??= "page";
      this.readyState = 2;
      this.#socket.close(code, reason);
    }
  }
  for (const [name, value] of Object.entries({ CONNECTING: 0, OPEN: 1, CLOSING: 2, CLOSED: 3 })) {
    Object.defineProperty(LiveWebSocket.prototype, name, { value });
  }
  handlerAttributes(LiveWebSocket, ["open", "message", "error", "close"]);

  class LiveEventSource extends window.EventTarget {
    static CONNECTING = 0;
    static OPEN = 1;
    static CLOSED = 2;
    readyState = 0;
    withCredentials = false;
    url: string;
    readonly #parser!: EventStreamParser;
    #request: http.ClientRequest | null = null;
    constructor(url: string) {
      super();
      if (!URL.canParse(String(url), window.document.baseURI)) {
        throw new window.DOMException(`"${url}" is no address`, "SyntaxError");
      }
      const target = new URL(String(url), window.document.baseURI);
      this.url = target.href;
      if (!isOwnServer(target) || signInAttempt.running) return new PendingEventSource(url);
      this.#parser = new EventStreamParser();
      connections.opened += 1;
      noteUpdateClient();
      network.answered.push({ url: target.href, type: "EventSource", source: "local-server" });
      this.#connect(target, awaitAnswer(target.href));
    }
    #connect(target: URL, answered?: () => void) {
      const id = this.#parser.lastEventId;
      const headers = {
        accept: "text/event-stream",
        "cache-control": "no-store",
        ...(id ? { "last-event-id": encodeURIComponent(id) } : {}),
      };
      const lostStream = () => {
        if (this.readyState !== 2) deliver(() => this.#lost(target));
      };
      this.#request = http.get(target, { headers }, (response) => {
        answered?.();
        const type = (response.headers["content-type"] ?? "").split(";")[0].trim().toLowerCase();
        if (response.statusCode !== 200 || type !== "text/event-stream") {
          response.destroy();
          deliver(() => this.#fail());
          return;
        }
        deliver(() => this.#opened());
        response.setEncoding("utf8");
        response.on("data", (part: string) => {
          for (const event of this.#parser.push(part))
            deliver(
              () => this.#received(event, target.origin),
              event.type === "message" ? event.data : `${event.type}\n${event.data}`,
            );
        });
        response.on("close", lostStream);
      });
      this.#request.on("error", () => {
        answered?.();
        if (this.readyState === 0) lostStream();
      });
    }
    #opened() {
      if (this.readyState === 2) return;
      this.readyState = 1;
      connections.open += 1;
      this.dispatchEvent(new window.Event("open"));
    }
    #received({ type, data, lastEventId }: StreamEvent, origin: string) {
      if (this.readyState === 2) return;
      connections.messages += 1;
      noteServerWords(data);
      this.dispatchEvent(new window.MessageEvent(type, { data, origin, lastEventId }));
    }
    // The stream ended: the browser connects again after the reconnection time.
    #lost(target: URL) {
      if (this.readyState === 2) return;
      if (this.readyState === 1) ended(false);
      this.readyState = 0;
      this.#parser.reset();
      setTimeout(() => {
        if (this.readyState === 0) this.#connect(target);
      }, this.#parser.reconnectionTime ?? RECONNECTION_MS).unref();
      this.dispatchEvent(new window.Event("error"));
    }
    // An answer that is no event stream ends it for good.
    #fail() {
      if (this.readyState === 2) return;
      this.readyState = 2;
      this.#parser.close();
      this.dispatchEvent(new window.Event("error"));
    }
    close() {
      if (this.readyState === 1) ended(true);
      this.readyState = 2;
      this.#parser.close();
      this.#request?.destroy();
    }
  }
  for (const [name, value] of Object.entries({ CONNECTING: 0, OPEN: 1, CLOSED: 2 })) {
    Object.defineProperty(LiveEventSource.prototype, name, { value });
  }
  handlerAttributes(LiveEventSource, ["open", "message", "error"]);
  return { WebSocket: LiveWebSocket, EventSource: LiveEventSource };
}
