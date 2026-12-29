// The JS realm supplies the configured epoch and whether Date follows
// virtual time. The Rust instance owns the timeline and all observations.
import EventImpl from "jsdom/lib/jsdom/living/events/Event-impl.js";
import { state } from "../host/artifacts.mjs";
import { fixedNow } from "../host/options.mts";
import { rules } from "../worker-rules.mts";

export const virtualNow = rules.dui_clock_now;
export const advanceVirtualTime = rules.dui_clock_advance;
export const clockReads = rules.dui_clock_reads;
export const lastMutationTime = rules.dui_clock_mutation;
export const noteStyleInputChange = rules.dui_clock_changed;
export const clockInstant = () =>
  rules.dui_clock_instant(fixedNow, state.virtualClock === true, false);
export const readClockInstant = () =>
  rules.dui_clock_instant(fixedNow, state.virtualClock === true, true);

// Retain jsdom's creation-time stamp through later dispatch. The frame
// getter must run with the original event receiver.
const createdAt = Symbol("created at");
type Stamp = { [createdAt]: number };

export function fixEventTimes() {
  Object.defineProperty(EventImpl.implementation.prototype, "timeStamp", {
    get(this: Stamp) {
      return this[createdAt];
    },
    set(this: Stamp) {
      this[createdAt] = performance.now();
    },
  });
}

export function fixFrameEventTimes(frame: Window & typeof globalThis) {
  const origin = rules.dui_event_relative(performance.now(), frame.performance.now());
  if (origin === 0) return;
  const { prototype } = frame.Event;
  const read = Object.getOwnPropertyDescriptor(prototype, "timeStamp")?.get;
  if (!read) throw new TypeError("Missing Event.timeStamp getter");
  const adjusted = {
    get timeStamp(): number {
      return rules.dui_event_relative(Reflect.apply(read, this, []), origin);
    },
  };
  const get = Object.getOwnPropertyDescriptor(adjusted, "timeStamp")?.get;
  Object.defineProperty(prototype, "timeStamp", { get });
}

// Track outstanding work in Rust. Promise ordering and rejections stay
// with the host and a checkpoint yields to the next Node turn.
let last = Promise.resolve();
export function hostWork<Result>(promise: Promise<Result>): Promise<Result> {
  rules.dui_host_started();
  const result = last.then(() => promise);
  last = Promise.allSettled([last, promise]).then(() => {
    rules.dui_host_completed();
  });
  return result;
}

export function hostTaskBoundary(): Promise<void> {
  return new Promise((resolve) => {
    const checkpoint = () => {
      if (rules.dui_host_quiet()) resolve();
      else last.then(() => setImmediate(checkpoint));
    };
    setImmediate(checkpoint);
  });
}
