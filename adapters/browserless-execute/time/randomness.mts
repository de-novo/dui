// The seeded randomness an application draws from, and how often it did.
import { createSeededPrng } from "../determinism.mts";
import { seed } from "../host/options.mts";

export let randomReads = 0;
export function noteRandomRead() {
  randomReads += 1;
}
/** The operations whose results stay random, because their algorithm draws where no seed reaches. */
export const unseededOperations = new Set<string>();
export const { nextUint32: seededUint32, random: seededRandom } = createSeededPrng(seed, {
  onRandom: noteRandomRead,
});
