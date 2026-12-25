// Leaving with step C: `node:worker_threads`. The client worker is one thread. MessageChannel
// works inside it (the worker makes one while it loads); a Worker thread is absent: only a served
// page asks one for its HTTP client, which the host's own loader replaces (step D).
import { absent, withAbsent } from "./host.cts";
const EventEmitter: typeof import("./events.cts") = require("./events.cts");
const timers: typeof import("./timers.cts") = require("./timers.cts");

/** One end of a channel: what it posts arrives at the other end, cloned, in a later task. */
class MessagePort extends EventEmitter {
  #other: MessagePort | undefined;
  #queue: unknown[] = [];
  #closed = false;

  /** Used by MessageChannel only. */
  pair(other: MessagePort): void {
    this.#other = other;
  }

  postMessage(message: unknown): void {
    const other = this.#other;
    if (this.#closed || !other || other.#closed) return;
    other.#queue.push(globalThis.structuredClone(message));
    other.#deliverLater();
  }

  #deliverLater(): void {
    if (this.listenerCount("message") === 0) return;
    timers.setImmediate(() => {
      while (this.#queue.length > 0 && this.listenerCount("message") > 0) {
        this.emit("message", this.#queue.shift());
      }
    });
  }

  override on(name: string | symbol, listener: (...args: any[]) => unknown): this {
    super.on(name, listener);
    if (name === "message") this.#deliverLater();
    return this;
  }

  /** The next message that has arrived, without waiting; Node's receiveMessageOnPort. */
  take(): { message: unknown } | undefined {
    return this.#queue.length > 0 ? { message: this.#queue.shift() } : undefined;
  }

  start(): void {}
  ref(): this {
    return this;
  }
  unref(): this {
    return this;
  }
  close(): void {
    this.#closed = true;
    this.#queue.length = 0;
    this.emit("close");
  }
}

class MessageChannel {
  readonly port1 = new MessagePort();
  readonly port2 = new MessagePort();
  constructor() {
    this.port1.pair(this.port2);
    this.port2.pair(this.port1);
  }
}

const exported = withAbsent("worker_threads", {
  isMainThread: true,
  threadId: 0,
  parentPort: null,
  workerData: null,
  /** undici marks its objects while it loads; nothing here ever copies them to another thread. */
  markAsUncloneable(): void {},
  MessageChannel,
  MessagePort,
  receiveMessageOnPort: (port: MessagePort) => port.take(),
  Worker: absent("worker_threads.Worker"),
});
export = exported;
