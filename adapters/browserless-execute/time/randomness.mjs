// The seeded randomness an application draws from, and how often it did.
import { createSeededPrng } from '../determinism.mjs';
import { seed } from '../host/options.mjs';

export let randomReads = 0;
export function noteRandomRead() {
  randomReads += 1;
}
export const { nextUint32: seededUint32, random: seededRandom } = createSeededPrng(seed, {
  onRandom: noteRandomRead,
});
