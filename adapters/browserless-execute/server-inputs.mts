// The clock and the randomness of a server entry. Its document must be the same on every run,
// and hold the values its client starts from.
import { defaultNow, fixPerformanceClock, fixRealmClock } from "./clock.mjs";
import { trackCompression } from "./compression-streams.mjs";
import { defaultSeed, hardwareConcurrency } from "./determinism.mjs";
import { seedHostRandomness } from "./host-randomness.mjs";
import { trackHostWork, watchHostWork } from "./server-host-work.mts";
import { installServerTimers } from "./server-timers.mts";
import { rules } from "./server-rules.mts";

const serverNow = rules.dui_server_now;

/** `noteUnseeded` receives the name of every operation whose result stays random. */
export function fixServerInputs(noteUnseeded: (name: string) => void) {
  fixRealmClock(globalThis, () => defaultNow + serverNow());
  watchHostWork();
  trackCompression(trackHostWork);
  installServerTimers();
  fixPerformanceClock(defaultNow, serverNow);
  seedHostRandomness(defaultSeed, noteUnseeded);
  // The process clocks count from an arbitrary point, here from the start.
  process.hrtime = Object.assign(
    ([seconds, nanoseconds]: [number, number] = [0, 0]): [number, number] => {
      const elapsed = rules.dui_server_elapsed(seconds, nanoseconds);
      return [Math.floor(elapsed / 1e9), ((elapsed % 1e9) + 1e9) % 1e9];
    },
    { bigint: () => BigInt(serverNow()) * 1_000_000n },
  );
  process.uptime = () => serverNow() / 1000;
  Object.defineProperty(Navigator.prototype, "hardwareConcurrency", {
    get: () => hardwareConcurrency,
    configurable: true,
    enumerable: true,
  });
  // Node stamps events with its own clock, not with `performance.now()`.
  const { get: hostTimeStamp } = Object.getOwnPropertyDescriptor(Event.prototype, "timeStamp")!;
  Object.defineProperty(Event.prototype, "timeStamp", {
    get() {
      return rules.dui_server_time_at(Reflect.apply(hostTimeStamp!, this, []));
    },
    configurable: true,
    enumerable: true,
  });
}
