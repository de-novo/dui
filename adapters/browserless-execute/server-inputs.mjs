// The clock and the randomness of a server entry. Its document must be the same on every run,
// and hold the values its client starts from.
import { defaultNow, fixPerformanceClock, fixRealmClock } from './clock.mjs';
import { defaultSeed, hardwareConcurrency } from './determinism.mjs';
import { seedHostRandomness } from './host-randomness.mjs';

export function fixServerInputs() {
  fixRealmClock(globalThis, () => defaultNow);
  fixPerformanceClock(defaultNow, () => 0);
  seedHostRandomness(defaultSeed);
  // The process clocks count from an arbitrary point: no time has passed since.
  process.hrtime = Object.assign(() => [0, 0], { bigint: () => 0n });
  process.uptime = () => 0;
  Object.defineProperty(Navigator.prototype, 'hardwareConcurrency', {
    get: () => hardwareConcurrency, configurable: true, enumerable: true,
  });
  // Node stamps events with its own time since the start, not with `performance.now()`.
  Object.defineProperty(Event.prototype, 'timeStamp', { get: () => 0, configurable: true, enumerable: true });
}
