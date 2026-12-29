import { inputs } from "../input-rules.mts";
// The clocks and the randomness of every window of this process.
import vm from "node:vm";
import { fixPerformanceClock, fixRealmClock, fixedDate } from "../clock.mts";
import { seedHostRandomness } from "../host-randomness.mts";
import { clockInstant, readClockInstant, virtualNow } from "../time/instant-host.mts";
import { seededRandom, unseededOperations } from "../time/randomness.mts";
import { rules } from "../worker-rules.mts";
import { fixedNow, seed } from "./options.mts";

/** The globals of the language itself, as a new context has them. */
export const languageGlobals = new Set<string>();

// These objects let a page see when its garbage goes. So can a Request with a signal.
function noticeCollectionObservers(realm: typeof globalThis) {
  for (const name of ["WeakRef", "FinalizationRegistry"] as const) {
    const native = realm[name];
    const noticed = new Proxy<Function>(native, {
      construct(target, args, newTarget) {
        const made: object = Reflect.construct(target, args, newTarget);
        rules.dui_memory_observed();
        return made;
      },
    });
    Object.defineProperty(native.prototype, "constructor", { value: noticed });
    Object.defineProperty(realm, name, { value: noticed, configurable: true, writable: true });
  }
}

// Replaces every clock and random source an application can reach, before the document
// exists. Each window, also that of a frame, is a new context; its language objects are
// replaced as it is created.
export function fixRealms() {
  globalThis.Date = fixedDate(globalThis.Date, clockInstant);
  fixPerformanceClock(fixedNow, () => virtualNow());
  // DOM engine draws must not advance the application stream.
  seedHostRandomness(inputs.dui_host_seed(seed), (name) => unseededOperations.add(name));
  const { createContext } = vm;
  vm.createContext = (...args) => {
    const realm = createContext(...args) as typeof globalThis & vm.Context;
    for (const name of Object.getOwnPropertyNames(realm)) languageGlobals.add(name);
    fixRealmClock(realm, readClockInstant);
    realm.Math.random = seededRandom;
    noticeCollectionObservers(realm);
    return realm;
  };
}
