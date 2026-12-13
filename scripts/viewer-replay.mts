// Offline evidence for a viewer flow. Never write to the project or its map.
import { execFile } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, existsSync, readdirSync, statSync } from "node:fs";
import { join, relative } from "node:path";
import { tmpdir } from "node:os";
import { promisify } from "node:util";
const run = promisify(execFile);
export type Job = {
  component: string;
  route: string;
  locale: string;
  width: number;
  height: number;
  timeMs?: number;
};
export function digest(root: string) {
  const h = createHash("sha256");
  function visit(p: string) {
    for (const entry of readdirSync(p, { withFileTypes: true }).sort((a, b) =>
      a.name < b.name ? -1 : a.name > b.name ? 1 : 0,
    )) {
      const file = join(p, entry.name);
      if (entry.isDirectory()) visit(file);
      else if (entry.isFile()) {
        const bytes = readFileSync(file);
        h.update(JSON.stringify([relative(root, file), bytes.length])).update(bytes);
      } else throw new Error("Build evidence requires regular files");
    }
  }
  visit(root);
  return h.digest("hex");
}
export function replayArgs(model: string, job: Job, root?: string) {
  const { component, route, locale, width, height, timeMs } = job;
  return [
    "expand",
    model,
    "--component",
    component,
    "--width",
    String(width),
    "--height",
    String(height),
    "--language",
    locale,
    "--execute",
    ...(root ? ["--execute-root", root] : []),
    "--execute-route",
    route,
    ...(timeMs === undefined ? [] : ["--execute-time-ms", String(timeMs)]),
  ];
}
export async function replay(binary: string, model: string, job: Job, root?: string) {
  const home = mkdtempSync(join(tmpdir(), "dui-viewer-"));
  const report = join(home, "details.json"),
    out = join(home, "expanded.json");
  const started = performance.now();
  try {
    const { stdout } = await run(
      binary,
      [...replayArgs(model, job, root), "--execution-report", report, "--out", out],
      {
        env: { ...process.env, HOME: home, DUI_OFFLINE: "1" },
        maxBuffer: 64 * 1024 * 1024,
        timeout: 120000,
      },
    );
    const summary = JSON.parse(stdout);
    const failure =
      summary.execution?.resourceLimit ?? summary.execution?.reason?.match(/^([a-z-]+):/)?.[1];
    return {
      job,
      elapsedMs: Math.round(performance.now() - started),
      failure,
      component: summary.component,
      status: summary.execution?.status ?? "unknown",
      verification: summary.execution?.verification?.reason,
      expanded: existsSync(out) && statSync(out).size > 0,
      details: existsSync(report) ? JSON.parse(readFileSync(report, "utf8")) : null,
    };
  } catch (error) {
    const e = error as { killed?: boolean; code?: string | number };
    return {
      job,
      elapsedMs: Math.round(performance.now() - started),
      status: e.killed ? "timeout" : e.code === "ENOENT" ? "missing-dependency" : "failed",
      details: null,
    };
  } finally {
    rmSync(home, { recursive: true, force: true });
  }
}
