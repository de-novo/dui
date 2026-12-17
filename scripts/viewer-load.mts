// Local, opt-in server and CLI measurements. Never infer browser frame rates,
// pixel accuracy or a safety audit from successful model reads.
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { createHash } from "node:crypto";
import {
  cpSync,
  lstatSync,
  readdirSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { cpus, platform, tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { setTimeout as pause } from "node:timers/promises";
import { observeInputs } from "./viewer-input-watch.mts";
import { compareInputs, evaluate } from "./viewer-readiness.mts";

const read = (file: string) => JSON.parse(readFileSync(file, "utf8"));
const digest = (file: string) => createHash("sha256").update(readFileSync(file)).digest("hex");
// Capture both contents and replacement metadata. This is an end-point
// comparison on generated inputs, not a monitor of all filesystem writes.
export function snapshotInputs(root: string, editedFile?: string) {
  const hash = createHash("sha256");
  function visit(relative: string) {
    const file = join(root, relative);
    const stat = lstatSync(file, { bigint: true });
    if (file === editedFile) {
      assert.ok(stat.isFile(), "Expected a regular fixture file");
      hash.update(JSON.stringify([relative, String(stat.ino), stat.mode.toString()]));
      return;
    }
    assert.ok(stat.isFile() || stat.isDirectory(), "Unexpected input file type");
    hash.update(
      JSON.stringify([
        relative,
        String(stat.ino),
        String(stat.ctimeNs),
        String(stat.mtimeNs),
        stat.mode.toString(),
        stat.isFile() ? digest(file) : null,
      ]),
    );
    if (stat.isDirectory())
      for (const name of readdirSync(file).sort()) visit(join(relative, name));
  }
  visit("");
  return hash.digest("hex");
}

// Only parse the private statistics file, never the process's stderr.
export function mapPeakBytes(system: string, output: string) {
  assert.ok(system === "darwin" || system === "linux", "Unsupported RSS platform");
  const mac = system === "darwin";
  const records = output
    .split("\n")
    .filter((line) => (mac ? line.includes("maximum resident set size") : line.trim().length));
  assert.equal(records.length, 1, "Expected one map peak");
  const match = (mac ? /^\s*(\d+)\s+maximum resident set size\s*$/ : /^(\d+)$/).exec(records[0]);
  const bytes = Number(match?.[1]) * (mac ? 1 : 1024);
  assert.ok(Number.isSafeInteger(bytes) && bytes > 0, "Invalid map peak");
  return bytes;
}

type Node = {
  kind: string;
  tag?: string;
  id: string;
  children?: Node[];
  props?: Record<string, { kind: string; value: string }>;
};
type Model = {
  screens: { route: string; component: string; name: string }[];
  components: { id: string; root: Node }[];
};

export function verifyLoad(model: Model, screens: number, items: number, iteration: number) {
  const components = new Map(model.components.map((c) => [c.id, c.root]));
  assert.equal(components.size, model.components.length);
  const routes = new Map(model.screens.map((s) => [s.route, s]));
  assert.equal(model.screens.length, screens);
  for (let i = 0; i < screens; i++) {
    const file = "view-" + i + ".html";
    const screen = routes.get("/" + file);
    assert.ok(screen);
    assert.equal(screen.name, "Records " + i + " run " + (i === 0 ? iteration : 0));
    const component = screen.component;
    assert.equal(component, file + "#document");
    const root = components.get(component);
    assert.ok(root);
    const pending = [root];
    const ids = new Set<string>();
    let seen = 0;
    while (pending.length) {
      const node = pending.pop()!;
      if (node.kind === "element" && node.tag === "li") {
        assert.ok(node.id && !ids.has(node.id), "Repeated list element");
        ids.add(node.id);
        assert.deepEqual(node.props?.["data-key"], { kind: "literal", value: String(seen++) });
      }
      for (let j = (node.children?.length ?? 0) - 1; j >= 0; j--) pending.push(node.children![j]);
    }
    assert.equal(seen, items);
  }
}

type Hot = {
  revision: number;
  watch?: { status: string };
  patch?: { changedFiles?: string[]; components?: { upsert?: unknown[] } };
};
async function withViewer<T>(
  binary: string,
  archive: string,
  env: NodeJS.ProcessEnv,
  run: (url: string, pid: number) => Promise<T>,
) {
  const server = spawn(binary, ["open", archive, "--no-open"], {
    env,
    stdio: ["ignore", "pipe", "inherit"],
  });
  const closed = new Promise<void>((done) => server.once("close", () => done()));
  try {
    const url = await new Promise<string>((ok, fail) => {
      const timer = setTimeout(() => fail(Error("Viewer did not start")), 15000);
      let output = "";
      server.stdout.on("data", (d) => {
        output += String(d);
        const url = output.match(/http:\/\/127\.0\.0\.1:\d+(?=\s|\/)/)?.[0];
        if (url) {
          clearTimeout(timer);
          ok(url);
        }
      });
      server.once("error", (err) => {
        clearTimeout(timer);
        fail(err);
      });
      server.once("exit", () => {
        clearTimeout(timer);
        fail(Error("Viewer exited"));
      });
    });
    assert.ok(server.pid);
    return await run(url, server.pid);
  } finally {
    server.kill("SIGTERM");
    const timer = setTimeout(() => server.kill("SIGKILL"), 3000);
    await closed;
    clearTimeout(timer);
  }
}

async function reload(binary: string, archive: string, project: string, env: NodeJS.ProcessEnv) {
  const file = join(project, "src/Orders.tsx");
  const original = snapshotInputs(project, file);
  const source = readFileSync(file, "utf8");
  let previous = source;
  // Events for this exact file include the harness writes. Also check its
  // replacement and modification metadata across each reload and shutdown.
  const stamp = () => {
    const stat = lstatSync(file, { bigint: true });
    return [stat.ino, stat.mode, stat.ctimeNs, stat.mtimeNs, stat.size];
  };
  let expected = stamp();
  try {
    return await withViewer(binary, archive, env, async (url) => {
      const get = async (path: string) => {
        const response = await fetch(url + path, {
          redirect: "error",
          signal: AbortSignal.timeout(10000),
        });
        assert.ok(response.ok);
        return response.json();
      };
      const runs = (await get("/archive/runs.json")) as { key: string }[];
      assert.equal(runs.length, 1);
      const api = "/api/source-model?run=" + encodeURIComponent(runs[0].key);
      async function waitFor(revision?: number) {
        const end = performance.now() + 15000;
        do {
          const hot = (await get(
            api + (revision === undefined ? "" : "&revision=" + revision),
          )) as Hot;
          if (
            hot.watch?.status === "ready" &&
            Number.isSafeInteger(hot.revision) &&
            (revision === undefined || hot.revision > revision)
          )
            return hot;
          await pause(10);
        } while (performance.now() < end);
        throw Error("Viewer did not publish the next revision");
      }
      let state = await waitFor();

      const reloadMs: number[] = [];
      for (let i = 0; i < 30; i++) {
        const marker = "Bench-" + i + "-complete";
        const next = source.replace(">Orders</h1>", ">" + marker + "</h1>");
        assert.notEqual(next, source);
        assert.equal(snapshotInputs(project, file), original, "Fixture changed between reloads");
        assert.equal(readFileSync(file, "utf8"), previous, "Edited file changed between reloads");
        assert.deepEqual(stamp(), expected);
        writeFileSync(file, next);
        previous = next;
        expected = stamp();
        const t = performance.now();
        state = await waitFor(state.revision);
        reloadMs.push(performance.now() - t);
        assert.equal(readFileSync(file, "utf8"), next, "Fixture changed during reload");
        assert.deepEqual(state.patch?.changedFiles, ["src/Orders.tsx"]);
        assert.ok(
          JSON.stringify(state.patch?.components?.upsert ?? []).includes(JSON.stringify(marker)),
          "Revision did not include the saved literal",
        );
      }
      return { reloadMs, missedUpdates: 0 };
    });
  } finally {
    assert.equal(
      snapshotInputs(project, file),
      original,
      "Fixture changed while the viewer was open",
    );
    assert.deepEqual(stamp(), expected);
    assert.equal(readFileSync(file, "utf8"), previous, "Fixture changed during shutdown");
  }
}

export async function measureLoad(
  binary: string,
  binaryHash: string,
  repeats: number,
  profileMaps = false,
  sessions = false,
  monitor = false,
) {
  assert.ok(Number.isSafeInteger(repeats) && repeats >= 1 && repeats <= 1000);
  assert.equal(digest(binary), binaryHash, "CLI differs from the replay inventory");
  if (profileMaps || sessions)
    assert.ok(["darwin", "linux"].includes(platform()), "Unsupported RSS platform");
  const scratch = mkdtempSync(join(tmpdir(), "dui-load-"));
  try {
    const home = join(scratch, "home");
    mkdirSync(home);
    const env = { ...process.env, HOME: home, DUI_OFFLINE: "1" };
    const mapRssBytes: Record<string, number> = {};
    let checkedMaps = 0;
    let observedWindows = 0;
    function fixturePath(name: string) {
      return monitor ? join(scratch, name, "input") : join(scratch, name);
    }
    async function observed<T>(root: string, edit: string | undefined, run: () => T | Promise<T>) {
      if (!monitor) return run();
      const result = await observeInputs(root, edit, run);
      observedWindows++;
      return result;
    }
    function map(project: string, args: string[], profile?: string) {
      const before = snapshotInputs(project);
      const stats = join(scratch, "rss-" + profile);
      const timing = platform() === "darwin" ? ["-l", "-o", stats] : ["-f", "%M", "-o", stats];
      const command = profile ? "/usr/bin/time" : binary;
      const prefix = profile ? [...timing, binary] : [];
      const start = performance.now();
      const raw = execFileSync(command, [...prefix, "map", project, ...args], {
        env: profile ? { ...env, LC_ALL: "C" } : env,
        encoding: "utf8",
        timeout: 120000,
        maxBuffer: 32 * 1024 * 1024,
        stdio: ["ignore", "pipe", "pipe"],
      });
      const ms = performance.now() - start;
      assert.equal(snapshotInputs(project), before, "Map changed its input tree");
      checkedMaps++;
      if (profile) mapRssBytes[profile] = mapPeakBytes(platform(), readFileSync(stats, "utf8"));
      const output = JSON.parse(raw).output;
      return { output, ms };
    }
    const archives = new Map<number, { root: string; output: string }>();
    async function scale(screens: number, items: number, count = 1, profile?: string) {
      const root = fixturePath(profile ?? "html-" + screens);
      mkdirSync(root, { recursive: true });
      const list = Array.from(
        { length: items },
        (_, i) => '<li data-key="' + i + '">Record ' + i + "</li>",
      ).join("");
      const writePage = (i: number, run: number) =>
        writeFileSync(
          join(root, "view-" + i + ".html"),
          `<!doctype html><html lang="en"><head><title>Records ${i} run ${run}</title></head><body><main><h1>Screen ${i}</h1><ol>${list}</ol></main></body></html>`,
        );
      for (let i = 0; i < screens; i++) writePage(i, 0);
      return observed(root, count > 1 ? join(root, "view-0.html") : undefined, async () => {
        const times = [];
        for (let i = 0; i < count; i++) {
          // Change the first page on every pass. An earlier archive can never
          // satisfy the next measurement by having the right totals alone.
          if (i > 0) writePage(0, i);
          if (monitor && i % 32 === 31) await pause(0);
          const { output, ms } = map(root, ["--html-dir", "."], profile);
          verifyLoad(read(join(output, "source-model.json")), screens, items, i);
          if (sessions && !profile) archives.set(screens, { root, output });
          times.push(ms);
        }
        return times;
      });
    }
    const firstMapMs = await scale(10, 60);
    const hundredScreensMs = await scale(100, 60);
    const thousandMs = await scale(1000, 60);
    const denseMs = await scale(1, 10000);
    const project = fixturePath("project");
    cpSync(join(import.meta.dirname, "../fixtures/source-model/src"), join(project, "src"), {
      recursive: true,
    });
    const hot = await observed(project, undefined, () => map(project, ["--entry", "src/App.tsx"]));
    firstMapMs.push(hot.ms);
    const updates = await observed(project, join(project, "src/Orders.tsx"), () =>
      reload(binary, hot.output, project, env),
    );
    const repeatedMs = await scale(2, 60, repeats);
    if (profileMaps) {
      // Separate fresh inputs keep the timer wrapper out of latency samples.
      await scale(10, 60, 1, "tenPages");
      await scale(100, 60, 1, "hundredPages");
      await scale(1000, 60, 1, "thousandPages");
      await scale(1, 10000, 1, "densePage");
    }
    const session = sessions
      ? await (async () => {
          const { measureSession } = await import("./viewer-session.mts");
          async function run(screens: number) {
            const fixture = archives.get(screens);
            assert.ok(fixture);
            const before = snapshotInputs(fixture.root);
            const trace = await observed(fixture.root, undefined, () =>
              withViewer(binary, fixture.output, env, (url, pid) =>
                measureSession(url, pid, screens),
              ),
            );
            assert.equal(snapshotInputs(fixture.root), before, "Viewer changed the fixture");
            return trace;
          }
          const normal = await run(10);
          const large = await run(1000);
          return { normal, large };
        })()
      : undefined;
    assert.equal(digest(binary), binaryHash, "CLI changed during measurement");
    return {
      benchmark: {
        platform: platform(),
        machine: cpus()[0].model,
        firstMapMs,
        hundredScreensMs,
        largeProjectScreens: 1000,
        elementsOnScreen: 10000,
        ...updates,
        ...(session
          ? {
              switchMs: [...session.normal.switchMs, ...session.large.switchMs],
              panZoomFps: Math.min(session.normal.fps, session.large.fps),
              normalPeakBytes: session.normal.rss.peakBytes,
              largePeakBytes: session.large.rss.peakBytes,
            }
          : {}),
        runs: repeatedMs.length,
        crashes: 0,
      },
      workload: {
        binaryHash,
        thousandMs,
        denseMs,
        repeatedMs,
        checkedMaps,
        ...(monitor
          ? { inputWatch: { observedWindows, transientProbes: observedWindows * 2 } }
          : {}),
        session,
        ...(profileMaps ? { mapRssBytes } : {}),
      },
    };
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

if (import.meta.main) {
  const [spec, binary, ...rest] = process.argv.slice(2);
  assert.ok(
    spec &&
      binary &&
      new Set(rest).size === rest.length &&
      rest.every((x) => x === "--map-rss" || x === "--viewer-session" || x === "--observe-inputs"),
    "Usage: node scripts/viewer-load.mts INVENTORY.json DUI [--map-rss] [--viewer-session] [--observe-inputs]",
  );
  const inventory = read(spec);
  const reports = inventory.reports.map((p: string) => read(resolve(dirname(spec), p)));
  assert.ok(
    compareInputs(inventory, reports).inputsMatch,
    "Reports do not match the load inventory",
  );
  const { campaign } = evaluate(inventory, reports);
  const result = await measureLoad(
    resolve(binary),
    inventory.binaryHash,
    1000,
    rest.includes("--map-rss"),
    rest.includes("--viewer-session"),
    rest.includes("--observe-inputs"),
  );
  console.log(JSON.stringify({ version: 1, campaign, cases: [], ...result }));
}
