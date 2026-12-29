// Sample in the compiler process so the measurement includes the same descendants
// and remains subject to the service deadline. Rust consumes samples in wire order.
import { spawnSync } from "node:child_process";

let lastSample: number | undefined;
export function memorySample(force = false) {
  const now = Date.now();
  if (!force && lastSample !== undefined && now - lastSample < 500) return null;
  lastSample = now;
  const rss = process.memoryUsage().rss;
  if (process.platform === "win32") return { rss };
  const ps = spawnSync("ps", ["-eo", "pid=,ppid=,rss="], { encoding: "utf8", timeout: 1000 });
  return { rss, processes: ps.error || ps.status !== 0 ? undefined : ps.stdout };
}
