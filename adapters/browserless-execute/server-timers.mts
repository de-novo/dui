// The timers of a server entry, on virtual time. A timer fires when nothing else is left to do,
// in the order of the due times, so the document does not depend on how fast the machine is.
import { AsyncResource } from "node:async_hooks";
import { syncBuiltinESMExports } from "node:module";
import timers from "node:timers";
import timersPromises from "node:timers/promises";
import { promisify } from "node:util";
import { wallClockNow } from "./host/wall-clock.mjs";
import { rules } from "./worker-rules.mts";

const { setImmediate: hostImmediate, setTimeout: hostTimeout } = timers;
type Callback = (...args: unknown[]) => unknown;
type Options = { signal?: AbortSignal; ref?: boolean };
const active = new Map<number, VirtualTimeout>();
let nextId = 1;
let running = false;
let firing: Callback | null = null;
let endTimers: () => void;
export const endlessTimers = new Promise<void>((resolve) => {
  endTimers = resolve;
});

class VirtualTimeout {
  #id = nextId++;
  #resource = new AsyncResource("Timeout");
  #callback: Callback;
  readonly recurring: boolean;
  #args: unknown[];
  #delay: number;
  #repeat: boolean;
  #referenced = true;
  constructor(callback: Callback, delay: number, args: unknown[], repeat: boolean) {
    this.#callback = callback;
    // A timer that sets itself again is a loop, as an interval is.
    this.recurring = repeat || callback === firing;
    this.#delay = delay;
    this.#args = args;
    this.#repeat = repeat;
    this.refresh();
  }
  /** Runs the callback in the asynchronous context that set the timer. */
  fire() {
    active.delete(this.#id);
    if (this.#repeat) this.refresh();
    firing = this.#callback;
    try {
      this.#resource.runInAsyncScope(this.#callback, this, ...this.#args);
    } finally {
      firing = null;
    }
  }
  refresh() {
    rules.dui_server_schedule(this.#id, this.#delay, this.recurring, this.#referenced);
    active.set(this.#id, this);
    run();
    return this;
  }
  close() {
    rules.dui_server_cancel(this.#id);
    active.delete(this.#id);
    return this;
  }
  ref() {
    rules.dui_server_reference(this.#id, true);
    this.#referenced = true;
    run();
    return this;
  }
  unref() {
    rules.dui_server_reference(this.#id, false);
    this.#referenced = false;
    return this;
  }
  hasRef() {
    return this.#referenced;
  }
  [Symbol.toPrimitive]() {
    return this.#id;
  }
  [Symbol.dispose]() {
    this.close();
  }
}

const immediatePending = () => process.getActiveResourcesInfo().includes("Immediate");

function run() {
  if (running) return;
  running = true;
  const pass = () => {
    const next = rules.dui_server_step(immediatePending(), wallClockNow());
    switch (next) {
      case 0:
        running = false;
        return;
      case -1:
        hostTimeout(pass, 1);
        return;
      case -2:
        hostImmediate(pass);
        return;
      case -3:
        endTimers();
        return;
      default:
        hostImmediate(pass);
        active.get(next)!.fire();
    }
  };
  hostImmediate(pass);
}

export async function entryIsIdle(stopped: () => boolean) {
  let quiet = 0;
  while (!rules.dui_server_idle(quiet) && !stopped()) {
    await new Promise<void>((resolve) => {
      hostTimeout(resolve, 1);
    });
    quiet = rules.dui_server_quiet(quiet, immediatePending());
  }
}

const schedule =
  (repeat: boolean) =>
  (callback: Callback, delay?: number, ...args: unknown[]) => {
    // Node's own function has the message for a callback that is none.
    if (typeof callback !== "function") return hostTimeout(callback);
    return new VirtualTimeout(callback, Number(delay), args, repeat);
  };
function clear(timer: unknown) {
  if (timer instanceof VirtualTimeout) timer.close();
  else if (typeof timer === "number" || typeof timer === "string")
    active.get(Number(timer))?.close();
}

function delayed(delay?: number, value?: unknown, { signal, ref = true }: Options = {}) {
  return new Promise((resolve, reject) => {
    const abort = () =>
      reject(
        Object.assign(new Error("The operation was aborted", { cause: signal?.reason }), {
          name: "AbortError",
          code: "ABORT_ERR",
        }),
      );
    if (signal?.aborted) {
      abort();
      return;
    }
    const timer = members.setTimeout(() => {
      signal?.removeEventListener("abort", cancel);
      resolve(value);
    }, delay);
    const cancel = () => {
      timer.close();
      abort();
    };
    signal?.addEventListener("abort", cancel, { once: true });
    if (!ref) timer.unref();
  });
}

const members = {
  setTimeout: schedule(false),
  setInterval: schedule(true),
  clearTimeout: clear,
  clearInterval: clear,
};
const promisedMembers = {
  setTimeout(delay?: number, value?: unknown, options?: Options) {
    return delayed(delay, value, options);
  },
  async *setInterval(delay?: number, value?: unknown, options?: Options) {
    for (;;) yield await delayed(delay, value, options);
  },
};

export function installServerTimers() {
  Object.defineProperty(members.setTimeout, promisify.custom, {
    value: promisedMembers.setTimeout,
  });
  for (const [name, value] of Object.entries(members)) {
    Object.defineProperty(value, "name", { value: name, configurable: true });
    for (const holder of [globalThis, timers])
      Object.defineProperty(holder, name, { value, configurable: true, writable: true });
  }
  Object.assign(timersPromises, promisedMembers);
  Object.assign(timersPromises.scheduler, {
    wait: (delay: number, options?: Options) => delayed(delay, undefined, options),
  });
  AbortSignal.timeout = (delay) => {
    const controller = new AbortController();
    members
      .setTimeout(() => {
        controller.abort(
          new DOMException("The operation was aborted due to timeout", "TimeoutError"),
        );
      }, delay)
      .unref();
    return controller.signal;
  };
  syncBuiltinESMExports();
}
/** Forgets all timers. An interval would keep the process alive after its document is written. */
export function stopServerTimers() {
  rules.dui_server_stop();
  active.clear();
}
