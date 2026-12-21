// Measures source-save to patched-model latency for any mapped project. The timer starts
// when a controlled write completes and ends when the viewer server's in-memory model
// revision is visible over HTTP; browser paint, app rebuild, and server startup are excluded.
import assert from "node:assert/strict";
import { execFileSync, spawn, type ChildProcess } from "node:child_process";
import { createWriteStream, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

type ServedViewer = "gpui" | "canvas";

// `dui open` serves the GPUI WebAssembly bundle when one is configured or embedded,
// and the legacy canvas shell otherwise. Latency stays on the model API either way.
async function servedViewer(url: string): Promise<ServedViewer> {
  const response = await fetch(url);
  assert.equal(response.status, 200, "GET /");
  assert.match(response.headers.get("content-type") ?? "", /^text\/html/);
  const html = await response.text();
  const gpui =
    html.includes("dui-render-gpui-web") ||
    html.includes('id="tools"') ||
    html.includes("id='tools'");
  const canvas = html.includes('<div id="root"></div>') || html.includes("<div id='root'></div>");
  if (gpui) {
    assert.equal(canvas, false, 'GPUI WebAssembly document also contains <div id="root"></div>');
    return "gpui";
  }
  assert.equal(canvas, true, 'legacy viewer document does not contain <div id="root"></div>');
  return "canvas";
}

function option(name: string, required = true): string | undefined {
  const index = process.argv.indexOf(name);
  const value = index >= 0 ? process.argv[index + 1] : undefined;
  if (required && !value) throw Error(`${name} is required`);
  return value;
}

const binary = resolve(option("--binary")!);
const project = resolve(option("--project")!);
const entry = option("--entry")!;
const editFile = option("--edit-file")!;
const token = option("--token")!;
const archiveOption = option("--archive", false);
const saves = Number(option("--saves", false) ?? "10");
const home = resolve(option("--home", false) ?? join(project, ".dui-hot-home"));
mkdirSync(home, { recursive: true });
const env = { ...process.env, HOME: home };
const archive = archiveOption
  ? resolve(archiveOption)
  : (
      JSON.parse(
        execFileSync(binary, ["map", project, "--entry", entry], {
          env,
          encoding: "utf8",
          maxBuffer: 20 * 1024 * 1024,
        }),
      ) as { output: string }
    ).output;

let server: ChildProcess | undefined;
try {
  server = spawn(binary, ["open", archive, "--no-open"], {
    env,
    stdio: ["ignore", "pipe", "pipe"],
  });
  let stderr = "";
  const stderrFile = option("--stderr-file", false);
  const stderrStream = stderrFile ? createWriteStream(resolve(stderrFile)) : undefined;
  server.stderr?.on("data", (chunk) => {
    stderr += String(chunk);
    stderrStream?.write(chunk);
  });
  const url = await new Promise<string>((resolveUrl, reject) => {
    let out = "";
    server?.stdout?.on("data", (chunk) => {
      out += String(chunk);
      const match = out.match(/http:\/\/127\.0\.0\.1:\d+/);
      if (match) resolveUrl(match[0]);
    });
    server?.on("exit", (code) => reject(Error(`dui open exited with ${code}: ${stderr}`)));
    setTimeout(() => reject(Error("dui open did not print a URL")), 10_000);
  });
  const shell = await servedViewer(url);
  const runs = (await (await fetch(`${url}/archive/runs.json`)).json()) as { key: string }[];
  const run = runs[0]?.key;
  assert.ok(run, "run key");
  const api = `${url}/api/source-model?run=${encodeURIComponent(run)}`;
  type Hot = {
    revision: number;
    statusRevision: number;
    watch?: { status?: string; reason?: string | null };
    patch?: {
      parsedFiles?: string[];
      changedFiles?: string[];
    };
  };
  const get = async (revision?: number) =>
    (await (
      await fetch(revision === undefined ? api : `${api}&revision=${revision}`)
    ).json()) as Hot;
  const waitReady = async () => {
    const start = performance.now();
    for (;;) {
      const hot = await get(0);
      if (hot.watch?.status === "ready") return hot;
      if (performance.now() - start > 300_000) {
        throw Error(`watcher did not become ready: ${hot.watch?.status} ${hot.watch?.reason}`);
      }
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
  };
  const waitRevision = async (revision: number, timeout = 30_000) => {
    const start = performance.now();
    for (;;) {
      const hot = await get(revision);
      if (hot.revision > revision) return { hot, ms: performance.now() - start };
      if (performance.now() - start > timeout) throw Error(`no hot revision after ${revision}`);
      await new Promise((resolve) => setTimeout(resolve, 8));
    }
  };

  let state = await waitReady();
  const path = join(project, editFile);
  const original = readFileSync(path, "utf8");
  assert.ok(original.includes(token), `${editFile} contains the edit token`);
  const latencies: number[] = [];
  const parsedFiles: string[][] = [];
  try {
    for (let index = 0; index < saves; index += 1) {
      const current = readFileSync(path, "utf8");
      const withoutPrevious = current.replace(/ hot-reload-\d+/g, "");
      const next = withoutPrevious.replace(token, `${token} hot-reload-${index}`);
      assert.notEqual(next, current, "controlled edit changes the source");
      writeFileSync(path, next);
      const written = performance.now();
      const result = await waitRevision(state.revision);
      latencies.push(performance.now() - written);
      parsedFiles.push(result.hot.patch?.parsedFiles ?? []);
      state = result.hot;
    }
  } finally {
    writeFileSync(path, original);
  }
  latencies.sort((a, b) => a - b);
  const percentile = (p: number) =>
    latencies[Math.min(latencies.length - 1, Math.ceil((p / 100) * latencies.length) - 1)];
  assert.equal(
    await servedViewer(url),
    shell,
    "GET / after the model update serves the same viewer",
  );
  console.log(
    JSON.stringify({
      ok: true,
      viewer: shell,
      timer:
        "completion of each controlled project file write until the changed in-memory model revision was visible from /api/source-model; excludes browser paint, app rebuild, and server startup",
      samplesMs: latencies.map((ms) => Math.round(ms * 10) / 10),
      medianMs: Math.round(percentile(50) * 10) / 10,
      p95Ms: Math.round(percentile(95) * 10) / 10,
      maxMs: Math.round(latencies[latencies.length - 1] * 10) / 10,
      parsedFiles,
    }),
  );
} finally {
  server?.kill("SIGTERM");
}
