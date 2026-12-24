// Only for generated load fixtures. The parent contains the fixture and a
// sibling probe directory. Never place calibration writes in the app itself.
import assert from "node:assert/strict";
import { type FSWatcher, mkdtempSync, readdirSync, rmSync, watch, writeFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { setTimeout as pause } from "node:timers/promises";

/**
 * Reports every change below `parent`, by its path from there. Off macOS and Windows, Node
 * follows a tree by looking at each entry after its event, so a file that is gone by then has
 * no event. There each folder has a watcher of its own, whose events come from the system. A
 * folder made later has none, but its own creation is reported.
 */
function watchTree(parent: string, changed: (path: string) => void): FSWatcher[] {
  if (process.platform === "darwin" || process.platform === "win32")
    return [watch(parent, { recursive: true }, (_, path) => path && changed(path))];
  const folders = readdirSync(parent, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => join(entry.parentPath, entry.name));
  return [parent, ...folders].map((folder) =>
    watch(folder, (_, name) => name && changed(relative(parent, join(folder, name)))),
  );
}

export async function observeInputs<T>(
  project: string,
  edit: string | undefined,
  run: () => T | Promise<T>,
) {
  const parent = dirname(project);
  const probes = mkdtempSync(join(parent, "signals-"));
  const ready = relative(parent, join(probes, "ready"));
  const start = relative(parent, join(probes, "start"));
  const end = relative(parent, join(probes, "end"));
  const allowed = edit && relative(parent, edit);
  const signals = new Set<string>();
  let active = false;
  let edited = false;
  let failure: Error | undefined;
  const watchers = watchTree(parent, (path) => {
    if (path === ready || path === start || path === end) signals.add(path);
    else if (!active) return;
    else if (allowed && path === allowed) edited = true;
    else failure ??= Error("Unexpected filesystem event in viewer input window");
  });
  for (const watcher of watchers)
    watcher.on("error", (error) => {
      failure ??= error;
    });
  async function check(signal: string) {
    const file = join(parent, signal);
    writeFileSync(file, "probe", { flag: "wx" });
    rmSync(file);
    const deadline = performance.now() + 5000;
    while (!signals.has(signal)) {
      if (failure) throw failure;
      assert.ok(performance.now() < deadline, "Missing transient filesystem probe");
      await pause(10);
    }
    // The OS can group events and deliver the marker before a sibling entry.
    await pause(100);
    if (failure) throw failure;
  }
  try {
    // watch() can return before the OS subscription is live. Establish
    // readiness with a separate persistent marker. The two transient probes
    // are still one-shot checks and cannot be retried after a missed event.
    const deadline = performance.now() + 5000;
    while (!signals.has(ready)) {
      if (failure) throw failure;
      assert.ok(performance.now() < deadline, "Input watcher did not become ready");
      writeFileSync(join(parent, ready), "ready");
      await pause(50);
    }
    await check(start);
    // macOS may deliver fixture creation events after watch() returns.
    // No child starts until the first transient marker has been drained.
    active = true;
    const result = await run();
    await check(end);
    assert.ok(!allowed || edited, "Missing intended fixture edit");
    return result;
  } finally {
    for (const watcher of watchers) watcher.close();
    rmSync(probes, { recursive: true, force: true });
  }
}
