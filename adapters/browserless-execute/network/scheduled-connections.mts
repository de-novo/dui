// Application signals run in the document realm. A controlled schedule
// never opens a transport or forwards messages from a development server.
import { window } from "../host/sandbox.mjs";
import { claim, deliver, cancel, scheduled } from "../time/delivery-host.mts";
import {
  enqueueVirtualTask,
  cancelVirtualTask,
  TASK_PRIORITY_USER_VISIBLE,
} from "../time/timer-arguments.mts";
import { executedOrigin, documentBaseUrl } from "./served-resources.mts";
import { handlerAttributes } from "./handler-attributes.mts";
import { network } from "./ledger.mts";

function pathOf(url: URL, socket: boolean) {
  const origin = new URL(executedOrigin());
  if (socket) origin.protocol = origin.protocol === "https:" ? "wss:" : "ws:";
  return url.href === origin.origin + url.pathname ? url.pathname : "";
}
function post(delay: number, callback: () => void) {
  return enqueueVirtualTask(callback, {
    kind: "delivery",
    priority: TASK_PRIORITY_USER_VISIBLE,
    delay,
    messageTarget: window,
    owner: window,
  });
}
function withdraw(id: number) {
  cancelVirtualTask(id, ["delivery"], window);
}

export function scheduledAnswer<T>(
  absolute: string,
  signal: AbortSignal | undefined,
  answer: () => T,
): T | Promise<T> {
  if (!scheduled) return answer();
  const task = claim("fetch", pathOf(new URL(absolute), false))?.[0];
  if (!task) return answer();
  return new Promise<T>((resolve, reject) => {
    const abort = () => {
      if (!cancel(task)) return;
      withdraw(id);
      reject(signal?.reason);
    };
    const id = post(task.delay, () => {
      signal?.removeEventListener("abort", abort);
      if (deliver(task)) resolve(answer());
    });
    signal?.addEventListener("abort", abort, { once: true });
  });
}

export function scheduledConnections() {
  if (!scheduled) return;
  class Connection extends window.EventTarget {
    url: string;
    readyState = 0;
    #stop: () => void;
    constructor(address: string, socket: boolean) {
      super();
      const url = new URL(String(address), documentBaseUrl());
      if (socket && (url.protocol === "https:" || url.protocol === "http:"))
        url.protocol = url.protocol === "https:" ? "wss:" : "ws:";
      this.url = url.href;
      const tasks = claim(socket ? "web-socket" : "event-source", pathOf(url, socket));
      const closed = socket ? 3 : 2;
      if (!tasks) {
        const entry = { url: this.url, type: socket ? "WebSocket" : "EventSource" };
        network.pending.push(entry);
        this.#stop = () => {
          const at = network.pending.indexOf(entry);
          if (at >= 0) network.pending.splice(at, 1);
          this.readyState = closed;
        };
        return;
      }
      const ids = tasks.map((t) =>
        post(t.delay, () => {
          const signal = deliver(t);
          if (!signal) return;
          this.readyState = t.state;
          const event =
            signal === "message"
              ? new window.MessageEvent(signal, { data: t.data, origin: url.origin })
              : signal === "close"
                ? new window.CloseEvent(signal, { code: 1000, wasClean: true })
                : new window.Event(signal);
          this.dispatchEvent(event);
        }),
      );
      this.#stop = () => {
        if (cancel(tasks[0])) ids.forEach(withdraw);
        this.readyState = closed;
      };
    }
    close() {
      this.#stop();
    }
  }
  class WebSocket extends Connection {
    static CONNECTING = 0;
    static OPEN = 1;
    static CLOSING = 2;
    static CLOSED = 3;
    constructor(url: string) {
      super(url, true);
    }
    send() {
      /* No outgoing transport. */
    }
  }
  class EventSource extends Connection {
    static CONNECTING = 0;
    static OPEN = 1;
    static CLOSED = 2;
    constructor(url: string) {
      super(url, false);
    }
  }
  for (const ctor of [EventSource, WebSocket]) {
    for (const name of ["CONNECTING", "OPEN", "CLOSED"] as const) {
      Object.defineProperty(ctor.prototype, name, { value: ctor[name] });
    }
  }
  Object.defineProperty(WebSocket.prototype, "CLOSING", { value: WebSocket.CLOSING });
  handlerAttributes(WebSocket.prototype, ["open", "message", "error", "close"]);
  handlerAttributes(EventSource.prototype, ["open", "message", "error"]);
  return { WebSocket, EventSource };
}
