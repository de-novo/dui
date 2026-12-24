// Leaving with step C: `node:worker_threads`. The client worker is one thread; only a served page
// asks a thread for its HTTP client, which the host's loader replaces.
import { absent, withAbsent } from "./host.cts";

const exported = withAbsent("worker_threads", {
  isMainThread: true,
  threadId: 0,
  parentPort: null,
  workerData: null,
  /** undici marks its objects while it loads; nothing here ever copies them to another thread. */
  markAsUncloneable(): void {},
  MessageChannel: absent("worker_threads.MessageChannel"),
  Worker: absent("worker_threads.Worker"),
  receiveMessageOnPort: absent("worker_threads.receiveMessageOnPort"),
});
export = exported;
