// The timers of a server entry, on virtual time. A timer fires when nothing else is left to do,
// in the order of the due times, so the document does not depend on how fast the machine is.
import { AsyncResource } from 'node:async_hooks';
import { syncBuiltinESMExports } from 'node:module';
import timers from 'node:timers';
import timersPromises from 'node:timers/promises';
import { promisify } from 'node:util';
import { wallClockNow } from './host/wall-clock.mjs';
import { hostIsWorking } from './server-host-work.mjs';

const { setImmediate: hostImmediate, setTimeout: hostTimeout } = timers;
const LONGEST_DELAY = 2 ** 31 - 1;
// An entry that never stops asking for immediates must not stop its timers.
const MAX_IMMEDIATE_PASSES = 10_000;
// The bounds of a document (`time/drain.mjs`). Recurring timers count here only while nothing
// else is due: an entry can poll for longer until its own time limit.
const MAX_RECURRING_CALLBACKS = 512;
const MAX_CALLBACKS = 8192;

const active = new Map();
let nextId = 1;
let running = false;
let firing = null;
let fired = 0;
let recurringFired = 0;
let endTimers;
/** Settles when the timers reach a bound. They never fire again. */
export const endlessTimers = new Promise((resolve) => { endTimers = resolve; });
export let serverNow = 0;

// When each virtual time began on the clock of the host, for what the host stamps itself.
const beginnings = [{ hostTime: 0, time: 0 }];
function advanceTo(time) {
  if (time <= serverNow) return;
  serverNow = time;
  beginnings.push({ hostTime: wallClockNow(), time });
}
/** The virtual time at a time of the host. */
export const serverTimeAt = (hostTime) => beginnings.findLast((beginning) => beginning.hostTime <= hostTime).time;

class VirtualTimeout {
  #id = nextId++;
  #resource = new AsyncResource('Timeout');
  #callback;
  #args;
  #delay;
  #repeat;
  #referenced = true;
  constructor(callback, delay, args, repeat) {
    this.#callback = callback;
    // A timer that sets itself again is a loop, as an interval is.
    this.recurring = repeat || callback === firing;
    this.#delay = delay >= 1 && delay <= LONGEST_DELAY ? Math.trunc(delay) : 1;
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
    this.due = serverNow + this.#delay;
    // Back to the end of the queue, for timers with the same due time.
    active.delete(this.#id);
    active.set(this.#id, this);
    run();
    return this;
  }
  close() { active.delete(this.#id); return this; }
  ref() { this.#referenced = true; run(); return this; }
  unref() { this.#referenced = false; return this; }
  hasRef() { return this.#referenced; }
  [Symbol.toPrimitive]() { return this.#id; }
  [Symbol.dispose]() { this.close(); }
}

function earliestTimer() {
  let earliest;
  for (const timer of active.values()) if (!earliest || timer.due < earliest.due) earliest = timer;
  return earliest;
}

function reachedBound() {
  const recurringOnly = [...active.values()].every((timer) => timer.recurring || !timer.hasRef());
  recurringFired = recurringOnly ? recurringFired + 1 : 0;
  fired += 1;
  return recurringFired > MAX_RECURRING_CALLBACKS || fired > MAX_CALLBACKS;
}

// Like the timers of Node, one that is not referenced keeps nothing alive: without any other
// it never fires.
function run() {
  if (running) return;
  running = true;
  let immediatePasses = 0;
  const pass = () => {
    if (![...active.values()].some((timer) => timer.hasRef())) {
      running = false;
    } else if (hostIsWorking()) {
      hostTimeout(pass, 1);
    } else if (process.getActiveResourcesInfo().includes('Immediate') && immediatePasses < MAX_IMMEDIATE_PASSES) {
      immediatePasses += 1;
      hostImmediate(pass);
    } else {
      if (reachedBound()) {
        // `running` stays set, so that no new timer starts them again.
        endTimers();
        return;
      }
      immediatePasses = 0;
      hostImmediate(pass);
      const timer = earliestTimer();
      advanceTo(timer.due);
      timer.fire();
    }
  };
  hostImmediate(pass);
}

// Quiet looks in a row that prove an entry idle: what one look starts, the next one sees.
const QUIET_LOOKS = 3;
const waitingForAnything = () => hostIsWorking() || process.getActiveResourcesInfo().includes('Immediate') ||
  [...active.values()].some((timer) => timer.hasRef());
/**
 * Settles when nothing is left that could continue the work of the entry by itself, unless `stopped`
 * says that nobody waits any more. It looks on the clock of the host and moves no virtual time.
 */
export async function entryIsIdle(stopped) {
  for (let quiet = 0; quiet < QUIET_LOOKS && !stopped();) {
    await new Promise((resolve) => { hostTimeout(resolve, 1); });
    quiet = waitingForAnything() ? 0 : quiet + 1;
  }
}

const schedule = (repeat) => (callback, delay, ...args) => {
  // Node's own function has the message for a callback that is none.
  if (typeof callback !== 'function') return hostTimeout(callback);
  return new VirtualTimeout(callback, Number(delay), args, repeat);
};
function clear(timer) {
  if (timer instanceof VirtualTimeout) timer.close();
  else if (typeof timer === 'number' || typeof timer === 'string') active.get(Number(timer))?.close();
}

function delayed(delay, value, { signal, ref = true } = {}) {
  return new Promise((resolve, reject) => {
    const abort = () => reject(Object.assign(new Error('The operation was aborted', { cause: signal.reason }), {
      name: 'AbortError', code: 'ABORT_ERR',
    }));
    if (signal?.aborted) {
      abort();
      return;
    }
    const timer = members.setTimeout(() => {
      signal?.removeEventListener('abort', cancel);
      resolve(value);
    }, delay);
    const cancel = () => {
      timer.close();
      abort();
    };
    signal?.addEventListener('abort', cancel, { once: true });
    if (!ref) timer.unref();
  });
}

const members = { setTimeout: schedule(false), setInterval: schedule(true), clearTimeout: clear, clearInterval: clear };
const promisedMembers = {
  setTimeout(delay, value, options) { return delayed(delay, value, options); },
  async *setInterval(delay, value, options) {
    for (;;) yield await delayed(delay, value, options);
  },
};

export function installServerTimers() {
  Object.defineProperty(members.setTimeout, promisify.custom, { value: promisedMembers.setTimeout });
  for (const [name, value] of Object.entries(members)) {
    Object.defineProperty(value, 'name', { value: name, configurable: true });
    for (const holder of [globalThis, timers]) Object.defineProperty(holder, name, { value, configurable: true, writable: true });
  }
  Object.assign(timersPromises, promisedMembers);
  timersPromises.scheduler.wait = (delay, options) => delayed(delay, undefined, options);
  AbortSignal.timeout = (delay) => {
    const controller = new AbortController();
    members.setTimeout(() => {
      controller.abort(new DOMException('The operation was aborted due to timeout', 'TimeoutError'));
    }, delay).unref();
    return controller.signal;
  };
  syncBuiltinESMExports();
}
/** Forgets all timers. An interval would keep the process alive after its document is written. */
export function stopServerTimers() {
  active.clear();
}
