// Nobody wants the result of a page once its caller is gone, however that went. The page itself
// may never see it, because it waits or computes without an end: a thread ends the process.
import { Worker } from "node:worker_threads";
import { callerProcess, servedMode } from "./options.mjs";

/** For the code of a thread: `endProcess()`, and `watchCaller(number)` where nothing tells of it. */
export const CALLER_WATCH = `
const endProcess = () => process.kill(process.pid, 'SIGKILL');
const watchCaller = (caller) => setInterval(() => process.ppid === caller || endProcess(), 1000);
`;

/** Watches the caller of a page that has no thread of its own for a server. */
export function endWithCaller() {
  if (servedMode) return;
  const code = `${CALLER_WATCH}watchCaller(require("node:worker_threads").workerData);`;
  const watch = new Worker(code, { eval: true, workerData: callerProcess });
  // A page goes on without it.
  watch.once("error", () => {}).unref();
}
