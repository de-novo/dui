// Connections this runtime never opens: sockets, event sources, workers and beacons.
import { define, window } from '../host/sandbox.mjs';
import { network } from './ledger.mjs';
import { liveConnections } from './live-connections.mts';

class PendingWebSocket extends window.EventTarget {
  constructor(url) {
    super();
    this.url = String(url);
    this.readyState = 0;
    network.pending.push({ url: this.url, type: 'WebSocket' });
  }
  send() {}
  close() { this.readyState = 3; }
}
class PendingEventSource extends window.EventTarget {
  constructor(url) {
    super();
    this.url = String(url);
    this.readyState = 0;
    network.pending.push({ url: this.url, type: 'EventSource' });
  }
  close() { this.readyState = 2; }
}
export function installConnections() {
  PendingWebSocket.CONNECTING = 0;
  PendingWebSocket.OPEN = 1;
  PendingWebSocket.CLOSING = 2;
  PendingWebSocket.CLOSED = 3;
  const live = liveConnections(PendingWebSocket, PendingEventSource);
  define('WebSocket', live?.WebSocket ?? PendingWebSocket);
  define('EventSource', live?.EventSource ?? PendingEventSource);
  if (!window.Worker) {
    define('Worker', class InertWorker {
      constructor(url) { network.pending.push({ url: String(url), type: 'Worker' }); }
      postMessage() {}
      terminate() {}
      addEventListener() {}
      removeEventListener() {}
    });
  }
  try {
    Object.defineProperty(window.navigator, 'sendBeacon', {
      configurable: true,
      value(url) {
        network.pending.push({ url: String(url), type: 'sendBeacon' });
        return false;
      },
    });
  } catch { /* navigator remains unknown rather than fabricated */ }
}
