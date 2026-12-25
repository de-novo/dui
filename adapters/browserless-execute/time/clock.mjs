// The fixed clock, the virtual time and the time of the last style input change.
import { state } from '../host/artifacts.mjs';
import { fixedNow } from '../host/options.mjs';

export let virtualNow = 0;
export let clockReads = 0;
// The DOM engine's own reads use the first function; only the application's are counted.
export const clockInstant = () => (state.virtualClock === true ? fixedNow + virtualNow : fixedNow);
export const readClockInstant = () => {
  clockReads += 1;
  return clockInstant();
};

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

// Two changes of the source are seconds apart. A page may count on that: the development build of
// React, for one, forgets after a second how many places of elements it has kept, and keeps
// none beyond a number. The date stays the declared one.
const BETWEEN_CHANGES_MS = 2000;
/** Lets time pass in a page that waited for its server. Timers that are due run late, not never. */
export function passTimeBetweenChanges() {
  virtualNow += BETWEEN_CHANGES_MS;
}
