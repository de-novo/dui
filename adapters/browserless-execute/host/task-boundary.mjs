// The host task boundary every phase of an execution waits on.

// A browser performs a microtask checkpoint after each task and empties that
// queue before choosing the next task. Yielding to a host task boundary is the
// executor's deterministic way to observe that the host microtask queue has
// emptied; the application never receives access to the host task source itself.
export function hostTaskBoundary() {
  return new Promise((resolve) => setImmediate(resolve));
}
