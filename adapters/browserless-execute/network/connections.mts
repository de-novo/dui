// Connections of the page. A dedicated worker uses only local script artifacts.
import { define, window } from "../host/sandbox.mjs";
import { network } from "./ledger.mts";
import { scheduledConnections } from "./scheduled-connections.mts";
import { liveConnections } from "./live-connections.mts";
import { installDedicatedWorkers } from "../dedicated/worker.mts";

class PendingWebSocket extends window.EventTarget {
  declare static CONNECTING: number;
  declare static OPEN: number;
  declare static CLOSING: number;
  declare static CLOSED: number;
  declare url: string;
  declare readyState: number;
  constructor(url: unknown) {
    super();
    this.url = String(url);
    this.readyState = 0;
    network.pending.push({ url: this.url, type: "WebSocket" });
  }
  send() {}
  close() {
    this.readyState = 3;
  }
}
class PendingEventSource extends window.EventTarget {
  declare url: string;
  declare readyState: number;
  constructor(url: unknown) {
    super();
    this.url = String(url);
    this.readyState = 0;
    network.pending.push({ url: this.url, type: "EventSource" });
  }
  close() {
    this.readyState = 2;
  }
}
export function installConnections() {
  PendingWebSocket.CONNECTING = 0;
  PendingWebSocket.OPEN = 1;
  PendingWebSocket.CLOSING = 2;
  PendingWebSocket.CLOSED = 3;
  const live = scheduledConnections() ?? liveConnections(PendingWebSocket, PendingEventSource);
  define("WebSocket", live?.WebSocket ?? PendingWebSocket);
  define("EventSource", live?.EventSource ?? PendingEventSource);
  installDedicatedWorkers(window);
  try {
    Object.defineProperty(window.navigator, "sendBeacon", {
      configurable: true,
      value(url: unknown) {
        network.pending.push({ url: String(url), type: "sendBeacon" });
        return false;
      },
    });
  } catch {
    /* navigator remains unknown rather than fabricated */
  }
}
