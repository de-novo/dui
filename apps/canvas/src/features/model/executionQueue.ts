// A reservation covers the entire pending job, including the pauses between
// polls. Limiting individual fetches still enqueues every card on the server.
type Job = {
  signal: AbortSignal;
  selected: () => boolean;
  run: () => Promise<void>;
};

export function executionQueue(limit: number) {
  if (!Number.isSafeInteger(limit) || limit < 1) throw Error("Invalid execution limit");
  const waiting = new Map<Job, () => void>();
  let active = 0;
  function pump() {
    while (active < limit && waiting.size) {
      let next: Job | undefined;
      for (const job of waiting.keys()) {
        next ??= job;
        if (job.selected()) {
          next = job;
          break;
        }
      }
      if (!next) return;
      const cancel = waiting.get(next);
      if (cancel) next.signal.removeEventListener("abort", cancel);
      waiting.delete(next);
      active++;
      const release = () => {
        active--;
        pump();
      };
      void next.run().then(release, release);
    }
  }
  return (job: Job) => {
    if (job.signal.aborted) return;
    const cancel = () => waiting.delete(job);
    waiting.set(job, cancel);
    job.signal.addEventListener("abort", cancel, { once: true });
    pump();
  };
}

// Two server workers plus one pair waiting for completion or handoff.
// Stay below the server's 16 retained results, even while cards are mounting.
export const scheduleExecution = executionQueue(4);

export function pollDelay(signal: AbortSignal, ms: number) {
  return new Promise<void>((resolve) => {
    if (signal.aborted) return resolve();
    const timer = setTimeout(done, ms);
    function done() {
      clearTimeout(timer);
      signal.removeEventListener("abort", done);
      resolve();
    }
    signal.addEventListener("abort", done, { once: true });
  });
}
