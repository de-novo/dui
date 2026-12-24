// The memory this process and its children use.
import { spawnSync } from "node:child_process";

let cached = { value: 0, at: 0 };

export function memoryBytes(force = false) {
  const now = Date.now();
  if (!force && cached.value > 0 && now - cached.at < 500) {
    return cached.value;
  }
  let total = process.memoryUsage().rss;
  if (process.platform === "win32") {
    cached = { value: total, at: now };
    return total;
  }
  const ps = spawnSync("ps", ["-eo", "pid=,ppid=,rss="], {
    encoding: "utf8",
    timeout: 1000,
  });
  if (ps.error || ps.status !== 0) {
    cached = { value: total, at: now };
    return total;
  }
  const children = new Map();
  for (const line of ps.stdout.split("\n")) {
    const match = line.trim().match(/^(\d+)\s+(\d+)\s+(\d+)$/);
    if (!match) continue;
    const [, pid, ppid, rss] = match;
    const rows = children.get(ppid) ?? [];
    rows.push({ pid, rss: Number(rss) * 1024 });
    children.set(ppid, rows);
  }
  const stack = [...(children.get(String(process.pid)) ?? [])];
  const seen = new Set();
  while (stack.length) {
    const child = stack.pop();
    if (!child || seen.has(child.pid)) continue;
    seen.add(child.pid);
    total += child.rss;
    stack.push(...(children.get(child.pid) ?? []));
  }
  cached = { value: total, at: now };
  return total;
}
