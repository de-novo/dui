import { inputs } from "../input-rules.mts";
// The clocks and the randomness of every window of this process.
import vm from "node:vm";
import { fixPerformanceClock, fixRealmClock, fixedDate } from "../clock.mts";
import { seedHostRandomness } from "../host-randomness.mts";
import { clockInstant, readClockInstant, virtualNow } from "../time/instant-host.mts";
import { seededRandom, unseededOperations } from "../time/randomness.mts";
import { fixedNow, seed } from "./options.mts";

/** The globals of the language itself, as a new context has them. */
export const languageGlobals = new Set<string>();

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
    return realm;
  };
}
