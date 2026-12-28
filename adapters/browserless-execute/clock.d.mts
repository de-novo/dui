export declare const defaultNow: number;
export declare function fixRealmClock(realm: typeof globalThis, now: () => number): void;
export declare function fixPerformanceClock(origin: number, now: () => number): void;
export declare function fixedDate(
  native: DateConstructor,
  instant?: number | (() => number),
): DateConstructor;
