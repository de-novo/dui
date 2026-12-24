// Leaving with step C: Node's timers over the host's event loop. The callbacks stay here; the
// loop says which id is due.
import { host, withAbsent } from "./host.cts";

type Callback = (...args: unknown[]) => void;

interface Entry {
  callback: Callback;
  args: unknown[];
  /** The interval of setInterval, in milliseconds. */
  repeat?: number;
  handle: Timeout | Immediate;
}

const entries = new Map<number, Entry>();

class Timeout {
  #id: number;
  #delay: number;
  #keepsAlive = true;
  constructor(id: number, delay: number) {
    this.#id = id;
    this.#delay = delay;
  }
  get id(): number {
    return this.#id;
  }
  /** A new id after the timer fired or was refreshed. */
  rearm(id: number): void {
    this.#id = id;
    if (!this.#keepsAlive) host.keepAlive(id, false);
  }
  ref(): this {
    this.#keepsAlive = true;
    host.keepAlive(this.#id, true);
    return this;
  }
  unref(): this {
    this.#keepsAlive = false;
    host.keepAlive(this.#id, false);
    return this;
  }
  hasRef(): boolean {
    return this.#keepsAlive;
  }
  refresh(): this {
    const entry = entries.get(this.#id);
    if (entry) {
      entries.delete(this.#id);
      host.cancel(this.#id);
      const id = host.schedule(this.#delay);
      entries.set(id, entry);
      this.rearm(id);
    }
    return this;
  }
  close(): this {
    clearTimeout(this);
    return this;
  }
  [Symbol.toPrimitive](): number {
    return this.#id;
  }
}

class Immediate {
  readonly id: number;
  constructor(id: number) {
    this.id = id;
  }
  ref(): this {
    return this;
  }
  unref(): this {
    return this;
  }
  hasRef(): boolean {
    return true;
  }
}

function delayOf(delay: unknown): number {
  const number = Number(delay);
  return Number.isFinite(number) && number >= 1 && number <= 2 ** 31 - 1 ? number : 1;
}

function setTimeout(callback: Callback, delay?: number, ...args: unknown[]): Timeout {
  const milliseconds = delayOf(delay);
  const id = host.schedule(milliseconds);
  const handle = new Timeout(id, milliseconds);
  entries.set(id, { callback, args, handle });
  return handle;
}

function setInterval(callback: Callback, delay?: number, ...args: unknown[]): Timeout {
  const milliseconds = delayOf(delay);
  const id = host.schedule(milliseconds);
  const handle = new Timeout(id, milliseconds);
  entries.set(id, { callback, args, repeat: milliseconds, handle });
  return handle;
}

function idOf(handle: unknown): number | undefined {
  if (handle instanceof Timeout || handle instanceof Immediate) return handle.id;
  return typeof handle === "number" ? handle : undefined;
}

function clearTimeout(handle: unknown): void {
  const id = idOf(handle);
  if (id === undefined) return;
  entries.delete(id);
  host.cancel(id);
}

function setImmediate(callback: Callback, ...args: unknown[]): Immediate {
  const id = host.immediate();
  const handle = new Immediate(id);
  entries.set(id, { callback, args, handle });
  return handle;
}

host.setTaskRunner((_kind, id) => {
  const entry = entries.get(id);
  if (!entry) return;
  entries.delete(id);
  if (entry.repeat !== undefined && entry.handle instanceof Timeout) {
    const next = host.schedule(entry.repeat);
    entries.set(next, entry);
    entry.handle.rearm(next);
  }
  entry.callback(...entry.args);
});

const promises = {
  setTimeout: (delay?: number, value?: unknown) =>
    new Promise((resolve) => setTimeout(() => resolve(value), delay)),
  setImmediate: (value?: unknown) => new Promise((resolve) => setImmediate(() => resolve(value))),
};

const exported = withAbsent("timers", {
  setTimeout,
  clearTimeout,
  setInterval,
  clearInterval: clearTimeout,
  setImmediate,
  clearImmediate: clearTimeout,
  promises,
});
export = exported;
