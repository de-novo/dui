// The fixed clock, the virtual time and the time of the last style input change.
import vm from 'node:vm';
import { fixPerformanceClock, fixRealmClock, fixedDate } from '../clock.mjs';
import { state } from '../host/artifacts.mjs';
import { fixedNow } from '../host/options.mjs';

export let virtualNow = 0;
export let clockReads = 0;
const clockInstant = () => (state.virtualClock === true ? fixedNow + virtualNow : fixedNow);
const readClockInstant = () => {
  clockReads += 1;
  return clockInstant();
};
// Replaces every clock an application can reach, before the document exists. The DOM engine
// stamps events, files and documents with this process's Date and takes the time of a frame's
// `performance` from the one here; those reads are its own and are not counted. Each window,
// also that of a frame, is a new context whose language clocks are replaced as it is created.
export function installClocks() {
  globalThis.Date = fixedDate(globalThis.Date, clockInstant);
  fixPerformanceClock(fixedNow, () => virtualNow);
  const { createContext } = vm;
  vm.createContext = (...args) => {
    const realm = createContext(...args);
    fixRealmClock(realm, readClockInstant);
    return realm;
  };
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
