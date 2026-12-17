// A reservation covers the entire pending job, including the pauses between
// polls. Limiting individual fetches still enqueues every card on the server.
type Job = {
  signal: AbortSignal;
  selected: () => boolean;
  run: () => Promise<void>;
};

export function executionQueue(limit: number, reserveSelection = false) {
  if (!Number.isSafeInteger(limit) || limit < 1) throw Error("Invalid execution limit");
  if (reserveSelection && limit < 2) throw Error("Missing background capacity");
  const waiting = new Map<Job, () => void>();
  let active = 0;
  let selectionBusy = false;
  function backgroundFull() {
    return active >= limit - Number(reserveSelection && !selectionBusy);
  }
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
      const priority = reserveSelection && !selectionBusy && next.selected();
      if (!priority && backgroundFull()) return;
      if (priority) selectionBusy = true;
      const cancel = waiting.get(next);
      if (cancel) next.signal.removeEventListener("abort", cancel);
      waiting.delete(next);
      active++;
      const release = () => {
        active--;
        if (priority) selectionBusy = false;
        pump();
      };
      void next.run().then(release, release);
    }
  }
  function schedule(job: Job) {
    if (job.signal.aborted) return;
    const cancel = () => waiting.delete(job);
    waiting.set(job, cancel);
    job.signal.addEventListener("abort", cancel, { once: true });
    // An ordinary arrival cannot fill the selected slot. Avoid scanning
    // the entire growing backlog on each mount of a large archive.
    if (!backgroundFull() || job.selected()) pump();
  }
  return Object.assign(schedule, { reprioritize: pump });
}

// Three background reservations keep one server worker fed. Reserve a fourth
// for the selected card. A running request keeps its reservation
// through selection changes and polling.
export const scheduleExecution = executionQueue(4, true);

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
