// The seeded randomness of the document.
import { createDeterministicCrypto, createSeededPrng } from '../determinism.mjs';
import { seed } from '../host/options.mjs';
import { define, window } from '../host/sandbox.mjs';

export let randomReads = 0;
const onRandomRead = () => {
  randomReads += 1;
};
const { nextUint32: seededUint32, random: seededRandom } = createSeededPrng(seed, {
  onRandom: onRandomRead,
});
const deterministicMath = Object.create(Math);

const baseCrypto = globalThis.crypto ?? window.crypto ?? null;
const deterministicCrypto = createDeterministicCrypto(baseCrypto, seededUint32, {
  TypeErrorCtor: window.TypeError,
  DOMExceptionCtor: window.DOMException,
  onRandom: onRandomRead,
});
export function installRandomness() {
  deterministicMath.random = seededRandom;
  define('Math', deterministicMath);
  define('crypto', deterministicCrypto);
}
