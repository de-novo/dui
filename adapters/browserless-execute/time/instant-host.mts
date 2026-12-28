// The JS realm supplies the configured epoch and whether Date follows
// virtual time. The Rust instance owns the timeline and all observations.
import { state } from "../host/artifacts.mjs";
import { fixedNow } from "../host/options.mjs";
import { rules } from "../worker-rules.mts";

export const virtualNow = rules.dui_clock_now;
export const advanceVirtualTime = rules.dui_clock_advance;
export const clockReads = rules.dui_clock_reads;
export const lastMutationTime = rules.dui_clock_mutation;
export const noteStyleInputChange = rules.dui_clock_changed;
export const clockInstant = () =>
  rules.dui_clock_instant(fixedNow, state.virtualClock === true, false);
export const readClockInstant = () =>
  rules.dui_clock_instant(fixedNow, state.virtualClock === true, true);
