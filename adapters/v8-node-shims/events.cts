// Leaving with step C: Node's EventEmitter, as jsdom, undici, readable-stream and the worker use it.
// Like Node's it is a function, not a class: readable-stream calls `EventEmitter.call(this)`, so no
// method may depend on private class state; the listeners live under a symbol.
import { withAbsent } from "./host.cts";

type Listener = (...args: any[]) => unknown;
type Name = string | symbol;
const LISTENERS = Symbol("listeners");
const ONCE = Symbol("once");

interface Wrapped extends Listener {
  [ONCE]?: Listener;
}

interface Emitter {
  [LISTENERS]?: Map<Name, Wrapped[]>;
  on(name: Name, listener: Listener): this;
  addListener(name: Name, listener: Listener): this;
  prependListener(name: Name, listener: Listener): this;
  once(name: Name, listener: Listener): this;
  prependOnceListener(name: Name, listener: Listener): this;
  removeListener(name: Name, listener: Listener): this;
  off(name: Name, listener: Listener): this;
  removeAllListeners(name?: Name): this;
  emit(name: Name, ...args: unknown[]): boolean;
  listenerCount(name: Name): number;
  listeners(name: Name): Listener[];
  rawListeners(name: Name): Listener[];
  eventNames(): Name[];
  setMaxListeners(count: number): this;
  getMaxListeners(): number;
}

const errorMonitor = Symbol("events.errorMonitor");

function listenersOf(emitter: Emitter): Map<Name, Wrapped[]> {
  if (!Object.hasOwn(emitter, LISTENERS)) {
    Object.defineProperty(emitter, LISTENERS, {
      value: new Map(),
      configurable: true,
      writable: true,
    });
  }
  return emitter[LISTENERS] as Map<Name, Wrapped[]>;
}

function add(emitter: Emitter, name: Name, listener: Listener, prepend: boolean): Emitter {
  if (typeof listener !== "function") {
    throw new TypeError(
      `The "listener" argument must be of type function. Received ${typeof listener}`,
    );
  }
  if (name !== "newListener" && emitter.listenerCount("newListener") > 0) {
    emitter.emit("newListener", name, (listener as Wrapped)[ONCE] ?? listener);
  }
  const map = listenersOf(emitter);
  const list = map.get(name) ?? [];
  if (prepend) list.unshift(listener);
  else list.push(listener);
  map.set(name, list);
  return emitter;
}

function onceWrapper(emitter: Emitter, name: Name, listener: Listener): Wrapped {
  const wrapped: Wrapped = (...args: unknown[]) => {
    emitter.removeListener(name, wrapped);
    return listener.apply(emitter, args);
  };
  wrapped[ONCE] = listener;
  return wrapped;
}

const methods: Omit<Emitter, typeof LISTENERS> & ThisType<Emitter> = {
  on(name, listener) {
    return add(this, name, listener, false) as never;
  },
  addListener(name, listener) {
    return add(this, name, listener, false) as never;
  },
  prependListener(name, listener) {
    return add(this, name, listener, true) as never;
  },
  once(name, listener) {
    return add(this, name, onceWrapper(this, name, listener), false) as never;
  },
  prependOnceListener(name, listener) {
    return add(this, name, onceWrapper(this, name, listener), true) as never;
  },
  removeListener(name, listener) {
    const map = listenersOf(this);
    const list = map.get(name);
    if (!list) return this;
    let index = list.length - 1;
    while (index >= 0 && list[index] !== listener && list[index][ONCE] !== listener) index--;
    if (index >= 0) {
      list.splice(index, 1);
      if (list.length === 0) map.delete(name);
      if (this.listenerCount("removeListener") > 0) this.emit("removeListener", name, listener);
    }
    return this;
  },
  off(name, listener) {
    return this.removeListener(name, listener);
  },
  removeAllListeners(name) {
    const map = listenersOf(this);
    if (name === undefined) map.clear();
    else map.delete(name);
    return this;
  },
  emit(name, ...args) {
    const map = listenersOf(this);
    if (name === "error") {
      for (const monitor of (map.get(errorMonitor) ?? []).slice()) monitor.apply(this, args);
    }
    const list = map.get(name);
    if (!list || list.length === 0) {
      if (name === "error") {
        const error = args[0];
        throw error instanceof Error ? error : new Error(`Unhandled error. (${String(error)})`);
      }
      return false;
    }
    // A copy: a listener may add or remove listeners while the event runs.
    for (const listener of list.slice()) listener.apply(this, args);
    return true;
  },
  listenerCount(name) {
    return listenersOf(this).get(name)?.length ?? 0;
  },
  listeners(name) {
    return (listenersOf(this).get(name) ?? []).map((entry) => entry[ONCE] ?? entry);
  },
  rawListeners(name) {
    return (listenersOf(this).get(name) ?? []).slice();
  },
  eventNames() {
    return [...listenersOf(this).keys()];
  },
  setMaxListeners() {
    return this;
  },
  getMaxListeners() {
    return EventEmitter.defaultMaxListeners;
  },
};

interface EventEmitterConstructor {
  new (): Emitter;
  (this: Emitter): void;
  prototype: Emitter;
  defaultMaxListeners: number;
  errorMonitor: symbol;
  EventEmitter: EventEmitterConstructor;
  init(this: Emitter): void;
}

const EventEmitter = function EventEmitter(this: Emitter) {
  listenersOf(this);
} as unknown as EventEmitterConstructor;
Object.assign(EventEmitter.prototype, methods);
EventEmitter.defaultMaxListeners = 10;
EventEmitter.errorMonitor = errorMonitor;
EventEmitter.EventEmitter = EventEmitter;
EventEmitter.init = function init(this: Emitter) {
  listenersOf(this);
};

function once(emitter: Emitter, name: Name): Promise<unknown[]> {
  return new Promise((resolve, reject) => {
    const onError = (error: unknown) => {
      emitter.removeListener(name, onEvent);
      reject(error);
    };
    const onEvent = (...args: unknown[]) => {
      if (name !== "error") emitter.removeListener("error", onError);
      resolve(args);
    };
    emitter.once(name, onEvent);
    if (name !== "error") emitter.once("error", onError);
  });
}

/** Calls `listener` once when `signal` aborts; returns a disposable that stops it. */
function addAbortListener(signal: AbortSignal, listener: (event: Event) => void) {
  if (signal.aborted) {
    queueMicrotask(() => listener(new Event("abort")));
  } else {
    signal.addEventListener("abort", listener, { once: true });
  }
  return {
    [Symbol.dispose ?? Symbol.for("Symbol.dispose")]() {
      signal.removeEventListener("abort", listener);
    },
  };
}

const exported = withAbsent(
  "events",
  Object.assign(EventEmitter, {
    once,
    addAbortListener,
    setMaxListeners() {},
    getEventListeners: (emitter: Emitter, name: Name) => emitter.listeners(name),
  }),
);
export = exported;
