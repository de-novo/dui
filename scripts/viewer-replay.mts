// Offline evidence for a viewer flow. Never write to the project or its map.
import { execFile } from "node:child_process";
import { createHash } from "node:crypto";
import {
  copyFileSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  existsSync,
  readdirSync,
  statSync,
  symlinkSync,
} from "node:fs";
import { dirname, join, relative } from "node:path";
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
export function selectedInputs(model: string, override?: string) {
  const sibling = join(dirname(model), "source-inputs.json");
  return override ?? (existsSync(sibling) ? sibling : undefined);
}

export type ReplayEnvironment = {
  origin?: string;
  inputs?: string;
  assetPrefix?: string;
  sitePrefix?: string;
};
export function replayArgs(
  model: string,
  job: Job,
  root?: string,
  environment?: ReplayEnvironment,
) {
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
    ...(environment?.sitePrefix ? ["--execute-site-prefix", environment.sitePrefix] : []),
    ...(environment?.assetPrefix ? ["--execute-asset-prefix", environment.assetPrefix] : []),
    ...(environment?.origin ? ["--execute-base-url", environment.origin + route] : []),
    ...(environment?.inputs ? ["--inputs", environment.inputs] : []),
    "--execute-route",
    route,
    ...(timeMs === undefined ? [] : ["--execute-time-ms", String(timeMs)]),
  ];
}
// CLI failure messages may embed untrusted paths and URLs. Classify only
// the leading CLI-owned text. Never split the payload into more diagnoses.
const scriptEvidence = "execution-input-missing: static document script evidence is unsupported: ";
const prefixes = [
  [
    "execution-input-missing: static document script evidence is unavailable: cannot parse HTML document completely",
    "incomplete-html",
  ],
  [scriptEvidence + "script src is outside the document origin: ", "script-origin"],
  [scriptEvidence + "script src ", "script-file"],
  [
    scriptEvidence + "an asynchronous or deferred classic script has no proven execution order",
    "script-order",
  ],
  [scriptEvidence + "an import map makes the module graph unproven", "script-import-map"],
  [
    "execution-input-missing: the server-rendered shell has no serialized boot-data contract",
    "missing-boot-data",
  ],
  [
    "execution-input-missing: a module entry requires the client boot-data contract",
    "missing-boot-data",
  ],
  [
    "execution-input-missing: a same-origin document script could not be executed",
    "script-execution",
  ],
  [
    "execution-proof-missing: document scripts did not only mutate the shipped markup",
    "unproven-document-mutation",
  ],
  [
    "execution-proof-missing: the executed tree does not contain the requested component root with source-map, component-marker, or entry-mount provenance",
    "unproven-component-root",
  ],
] as const;

const missingModuleCauses = ["missing-module-entry", "missing-module-dependency"] as const;

export function executionCause(reason: unknown, evidence?: unknown) {
  // Module messages can be thrown by application code. Only the worker's
  // structured loader evidence identifies a missing entry or import.
  if (typeof reason !== "string") return;
  const failure = ["execution-module-error", "execution-runtime-error"].find((code) =>
    reason.startsWith(code + ":"),
  );
  if (failure) {
    if (
      !evidence ||
      typeof evidence !== "object" ||
      !("code" in evidence) ||
      evidence.code !== failure ||
      !("error" in evidence)
    )
      return;
    const error = evidence.error;
    if (
      !error ||
      typeof error !== "object" ||
      !("phase" in error) ||
      error.phase !== "module-load" ||
      !("missingModule" in error)
    )
      return;
    if (error.missingModule === "entry" && failure === "execution-module-error")
      return missingModuleCauses[0];
    if (error.missingModule === "dependency") return missingModuleCauses[1];
    return;
  }
  return prefixes.find(([prefix]) => reason.startsWith(prefix))?.[1];
}

export function knownExecutionCause(code: unknown) {
  return (
    missingModuleCauses.find((name) => name === code) ??
    prefixes.find(([, name]) => name === code)?.[1]
  );
}

export async function replay(
  binary: string,
  model: string,
  job: Job,
  root?: string,
  environment?: ReplayEnvironment,
) {
  const home = mkdtempSync(join(tmpdir(), "dui-viewer-"));
  const report = join(home, "details.json"),
    out = join(home, "expanded.json");
  const started = performance.now();
  try {
    // Expansion can materialize a newly discovered asset beside its model.
    // Give each job private files, including on timeout and parallel replays.
    const archive = dirname(model);
    const isolated = join(home, "source-model.json");
    copyFileSync(model, isolated);
    for (const file of readdirSync(archive, { withFileTypes: true })) {
      if (file.name !== "snapshot.json" && !file.name.startsWith("asset-")) continue;
      if (!file.isFile()) throw new Error("Expected regular archive files");
      copyFileSync(join(archive, file.name), join(home, file.name));
    }
    const inputs = selectedInputs(model, environment?.inputs);
    const artifact = root ?? join(archive, "browserless-next");
    // Archived route shells use paths relative to the model directory.
    // Keep the build as the same read-only input used by --execute-root.
    if (!root) symlinkSync(artifact, join(home, "browserless-next"), "junction");
    const { stdout } = await run(
      binary,
      [
        ...replayArgs(isolated, job, artifact, { ...environment, inputs }),
        "--execution-report",
        report,
        "--out",
        out,
      ],
      {
        env: {
          PATH: process.env.PATH,
          HOME: home,
          DUI_OFFLINE: "1",
          RUST_MIN_STACK: process.env.RUST_MIN_STACK,
        },
        maxBuffer: 64 * 1024 * 1024,
        timeout: 120000,
      },
    );
    const summary = JSON.parse(stdout);
    const failure =
      summary.execution?.resourceLimit ?? summary.execution?.reason?.match(/^([a-z-]+):/)?.[1];
    const cause =
      summary.execution?.status === "execution-failed" && !summary.execution.resourceLimit
        ? executionCause(summary.execution.reason, summary.execution.evidence)
        : undefined;
    return {
      job,
      elapsedMs: Math.round(performance.now() - started),
      failure,
      ...(cause ? { executionCause: cause } : {}),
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
