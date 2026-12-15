// Both halves of an executed document must see the same instant, including
// module-level initializers. Worker resource accounting uses the host clock.
export const defaultNow = 1735689600000; // 2025-01-01T00:00:00Z

export function fixedDate(NativeDate, instant = defaultNow) {
  const now = typeof instant === 'function' ? instant : () => instant;
  class Date extends NativeDate {
    constructor(...args) {
      super(...(args.length === 0 ? [now()] : args));
    }
    static now() { return now(); }
  }
  // Keep native own properties for clients that wrap global constructors
  // by copying descriptors. Inherited static methods would be lost.
  for (const key of ['UTC', 'parse', 'length', 'name']) {
    Object.defineProperty(Date, key, Object.getOwnPropertyDescriptor(NativeDate, key));
  }
  // Calling Date as a function ignores arguments and returns a local date string.
  const clock = new Proxy(Date, {
    apply() { return new NativeDate(now()).toString(); },
  });
  Date.prototype.constructor = clock;
  return clock;
}
