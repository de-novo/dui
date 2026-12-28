// The worker serves one live page. Capture only differences when its clock
// takes a report, before a later timer can change the selected document.
let sample: (() => void) | undefined;

export function observeReplayTime(read?: () => void) {
  sample = read;
}

export function captureReplayTime() {
  sample?.();
}
