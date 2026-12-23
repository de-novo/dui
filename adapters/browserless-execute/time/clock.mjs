// The fixed clock, the seeded randomness and the time of the last style input change.
import { createDeterministicCrypto, createSeededPrng, fixedDate } from '../determinism.mjs';
import { state } from '../host/artifacts.mjs';
import { fixedNow, seed } from '../host/options.mjs';
import { define, window } from '../host/sandbox.mjs';

// Deterministic clock and randomness inside the vm context.
export let virtualNow = 0;
export let clockReads = 0;
export let randomReads = 0;
const readClockInstant = () => {
  clockReads += 1;
  return state.virtualClock === true ? fixedNow + virtualNow : fixedNow;
};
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
export function installDeterministicGlobals() {
  define('Date', fixedDate(window.Date, readClockInstant));
  deterministicMath.random = seededRandom;
  define('Math', deterministicMath);
  define('crypto', deterministicCrypto);
}

// The virtual time of the last change to any input the style system reads: a document
// mutation, a form-control IDL state change or a CSSOM write. The document is quiet —
// and can settle — once no such input has changed for SETTLE_QUIET_MS.
export let lastMutationTime = 0;
export function noteStyleInputChange() {
  lastMutationTime = virtualNow;
}
export function advanceVirtualTime(time) {
  virtualNow = Math.max(virtualNow, time);
}
