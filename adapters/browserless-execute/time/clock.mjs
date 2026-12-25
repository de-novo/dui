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
