// The real clock of this process, only for the worker's own resource accounting. The clock
// that the application and the DOM engine read is replaced in `host/sandbox.mjs`.
export const wallClockNow = performance.now.bind(performance);
