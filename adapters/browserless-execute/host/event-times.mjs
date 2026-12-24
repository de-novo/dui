// `Event.timeStamp` counts from the time origin of the window, as `performance.now()` does
// (DOM §2.2, HR-Time §6). The DOM engine stamps its events with `Date.now()`.
import EventImpl from 'jsdom/lib/jsdom/living/events/Event-impl.js';

const createdAt = Symbol('created at');

// The engine assigns the property in its constructor, which calls the setter.
export function fixEventTimes() {
  Object.defineProperty(EventImpl.implementation.prototype, 'timeStamp', {
    get() { return this[createdAt]; },
    set() { this[createdAt] = performance.now(); },
  });
}

/** A frame created later has a later time origin. */
export function fixFrameEventTimes(frame) {
  const start = performance.now() - frame.performance.now();
  if (start === 0) return;
  const { prototype } = frame.Event;
  const { get } = Object.getOwnPropertyDescriptor(prototype, 'timeStamp');
  const { get: timeStamp } = Object.getOwnPropertyDescriptor({
    get timeStamp() { return Reflect.apply(get, this, []) - start; },
  }, 'timeStamp');
  Object.defineProperty(prototype, 'timeStamp', { get: timeStamp });
}
