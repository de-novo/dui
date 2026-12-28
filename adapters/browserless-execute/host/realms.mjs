// The clocks and the randomness of every window of this process.
import vm from 'node:vm';
import { fixPerformanceClock, fixRealmClock, fixedDate } from '../clock.mjs';
import { seedHostRandomness } from '../host-randomness.mjs';
import { clockInstant, readClockInstant, virtualNow } from '../time/instant-host.mts';
import { seededRandom, unseededOperations } from '../time/randomness.mjs';
import { fixedNow, seed } from './options.mjs';

// The DOM engine takes times and random values from this process on its own account. They get
// a stream of their own, so that they do not move the values the application draws.
const HOST_SEED_MASK = 0x5bd1e995;

/** The globals of the language itself, as a new context has them. */
export const languageGlobals = new Set();

// Replaces every clock and random source an application can reach, before the document
// exists. Each window, also that of a frame, is a new context; its language objects are
// replaced as it is created.
export function fixRealms() {
  globalThis.Date = fixedDate(globalThis.Date, clockInstant);
  fixPerformanceClock(fixedNow, () => virtualNow());
  seedHostRandomness(seed ^ HOST_SEED_MASK, (name) => unseededOperations.add(name));
  const { createContext } = vm;
  vm.createContext = (...args) => {
    const realm = createContext(...args);
    for (const name of Object.getOwnPropertyNames(realm)) languageGlobals.add(name);
    fixRealmClock(realm, readClockInstant);
    realm.Math.random = seededRandom;
    return realm;
  };
}
