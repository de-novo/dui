// Both halves of an executed document must see the same instant, including
// module-level initializers. Worker resource accounting uses the host clock.
export const defaultNow = 1735689600000; // 2025-01-01T00:00:00Z

/**
 * `NativeDate` with `instant` as the current time. The native constructor stays its own
 * realm's Date, so that instances, subclasses and copied descriptors behave as before, and
 * it reads no other clock when code reaches it through an instance. The Chrome captures
 * run this function from its source text: it must not use anything outside itself.
 */
export function fixedDate(NativeDate, instant = defaultNow) {
  const read = typeof instant === 'function' ? instant : () => instant;
  const clock = new Proxy(NativeDate, {
    construct(target, args, newTarget) {
      return Reflect.construct(target, args.length === 0 ? [read()] : args, newTarget === clock ? target : newTarget);
    },
    // Calling Date as a function ignores arguments and returns a local date string.
    apply() { return new NativeDate(read()).toString(); },
  });
  const { now } = { now() { return read(); } };
  Object.defineProperty(NativeDate, 'now', { value: now, configurable: true, writable: true });
  NativeDate.prototype.constructor = clock;
  return clock;
}

// A date format uses the current time when the application gives it none (ECMA-402 §11.3).
function fixDateTimeFormat({ prototype }, now) {
  const nativeFormat = Object.getOwnPropertyDescriptor(prototype, 'format').get;
  const nativeParts = prototype.formatToParts;
  const bound = new WeakMap();
  const members = Object.getOwnPropertyDescriptors({
    get format() {
      const native = Reflect.apply(nativeFormat, this, []);
      if (!bound.has(this)) bound.set(this, (date) => native(date === undefined ? now() : date));
      return bound.get(this);
    },
    formatToParts(date) {
      return Reflect.apply(nativeParts, this, [date === undefined ? now() : date]);
    },
  });
  for (const [name, descriptor] of Object.entries(members)) {
    Object.defineProperty(prototype, name, { ...descriptor, enumerable: false });
  }
}

function fixTemporal({ Instant, Now }, now) {
  const instant = () => Instant.fromEpochMilliseconds(now());
  const zoned = (zone) => instant().toZonedDateTimeISO(zone === undefined ? Now.timeZoneId() : zone);
  const members = {
    instant() { return instant(); },
    zonedDateTimeISO(zone) { return zoned(zone); },
    plainDateTimeISO(zone) { return zoned(zone).toPlainDateTime(); },
    plainDateISO(zone) { return zoned(zone).toPlainDate(); },
    plainTimeISO(zone) { return zoned(zone).toPlainTime(); },
  };
  for (const [name, value] of Object.entries(members)) {
    Object.defineProperty(Now, name, { value, configurable: true, writable: true });
  }
}

/** Replaces every clock of the language in one realm. `realm` is its global object. */
export function fixRealmClock(realm, now) {
  Object.defineProperty(realm, 'Date', { value: fixedDate(realm.Date, now), configurable: true, writable: true });
  fixDateTimeFormat(realm.Intl.DateTimeFormat, now);
  if (realm.Temporal) fixTemporal(realm.Temporal, now);
}

/** Replaces the clock of `performance` in this process, which the DOM engine reads too. */
export function fixPerformanceClock(timeOrigin, now) {
  Object.defineProperty(performance, 'now', { value: { now() { return now(); } }.now, configurable: true, writable: true });
  Object.defineProperty(performance, 'timeOrigin', { value: timeOrigin, configurable: true });
}
