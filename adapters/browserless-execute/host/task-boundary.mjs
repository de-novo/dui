// The host task boundary every phase of an execution waits on.

// Work that threads of this process do for the application, such as a digest. When it ends
// depends on the machine, so the next task waits for it, and results arrive in call order.
let unfinished = 0;
let last = Promise.resolve();
export function hostWork(promise) {
  unfinished += 1;
  // Nothing here handles the result, so a failure the application ignores is still reported.
  const result = last.then(() => promise);
  last = Promise.allSettled([last, promise]).then(() => {
    unfinished -= 1;
  });
  return result;
}

// A browser performs a microtask checkpoint after each task and empties that
// queue before choosing the next task. Yielding to a host task boundary is the
// executor's deterministic way to observe that the host microtask queue has
// emptied; the application never receives access to the host task source itself.
export function hostTaskBoundary() {
  return new Promise((resolve) => {
    const checkpoint = () => {
      if (unfinished === 0) resolve();
      else last.then(() => setImmediate(checkpoint));
    };
    setImmediate(checkpoint);
  });
}
