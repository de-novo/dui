// Leaving with step C: `node:diagnostics_channel`. undici makes its channels while it loads; no one
// subscribes in this host, so every channel stays silent.
import { withAbsent } from "./host.cts";

function channel(name: string | symbol) {
  return {
    name,
    hasSubscribers: false,
    publish(): void {},
    subscribe(): void {},
    unsubscribe(): boolean {
      return false;
    },
    bindStore(): void {},
    unbindStore(): boolean {
      return false;
    },
    runStores<T>(
      _data: unknown,
      callback: (...args: any[]) => T,
      thisArg?: unknown,
      ...args: unknown[]
    ): T {
      return callback.apply(thisArg, args);
    },
  };
}

function tracingChannel(name: string) {
  const parts = ["start", "end", "asyncStart", "asyncEnd", "error"] as const;
  const channels = Object.fromEntries(
    parts.map((part) => [part, channel(`tracing:${name}:${part}`)]),
  );
  return {
    ...channels,
    hasSubscribers: false,
    subscribe(): void {},
    unsubscribe(): boolean {
      return false;
    },
    traceSync<T>(
      callback: (...args: any[]) => T,
      _context?: unknown,
      thisArg?: unknown,
      ...args: unknown[]
    ): T {
      return callback.apply(thisArg, args);
    },
    tracePromise<T>(
      callback: (...args: any[]) => Promise<T>,
      _context?: unknown,
      thisArg?: unknown,
      ...args: unknown[]
    ): Promise<T> {
      return callback.apply(thisArg, args);
    },
    traceCallback<T>(
      callback: (...args: any[]) => T,
      _position?: number,
      _context?: unknown,
      thisArg?: unknown,
      ...args: unknown[]
    ): T {
      return callback.apply(thisArg, args);
    },
  };
}

const exported = withAbsent("diagnostics_channel", {
  channel,
  tracingChannel,
  hasSubscribers: () => false,
  subscribe(): void {},
  unsubscribe(): boolean {
    return false;
  },
});
export = exported;
