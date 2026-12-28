// Host objects are opaque to the replay contract. Keep a single live snapshot
// for the current step and collect only differences when its clock takes it.
export let selectedTimeSnapshot: object | null = null;
export let restCaptured = false;
let sample: (() => void) | undefined;

export function beginReplayStep() {
  sample = undefined;
  selectedTimeSnapshot = null;
  restCaptured = false;
}

export function observeReplayTime(read?: () => void) {
  sample = read;
}

export function captureReplayTime(snapshot: object) {
  selectedTimeSnapshot = snapshot;
  sample?.();
}

export function markRestCaptured() {
  restCaptured = true;
}
