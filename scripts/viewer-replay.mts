// Offline evidence for a viewer flow. Never write to the project or its map.
import { execFile } from "node:child_process";
import { createHash } from "node:crypto";
import {
  copyFileSync,
  mkdirSync,
  lstatSync,
  writeFileSync,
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

// A response signature identifies a candidate font. Only the renderer can
// establish that the font decoded and actually supplied a glyph.
const fontSignatures = new Map([
  ["font/woff", 0x774f4646],
  ["font/woff2", 0x774f4632],
  ["font/ttf", 0x00010000],
  ["font/otf", 0x4f54544f],
]);

function directFontUrl(url: string) {
  const parsed = URL.parse(url);
  return (
    parsed?.protocol === "https:" &&
    !parsed.username &&
    !parsed.password &&
    !parsed.hash &&
    parsed.href === url
  );
}

// Runtime resource budgets of the CLI loader (`crates/dui/src/remote_resources.rs`):
// images, icons and script reads that execution fetched into the same v1 cache.
export const runtimeResourceBudget = {
  count: 96, // MAX_RUNTIME_RESOURCES
  bytes: 8 * 1024 * 1024, // MAX_RUNTIME_RESOURCE_BYTES
  totalBytes: 32 * 1024 * 1024, // MAX_TOTAL_RUNTIME_RESOURCE_BYTES
};

// Read a deliberately small subset of the v1 remote cache. Hold the exact
// bytes we hashed so parallel jobs cannot observe different cache generations.
// Stylesheets and direct fonts keep their own rules; every other successful
// response is a runtime resource bounded by the runtime loader's budgets.
export function stylesheetSnapshot(root: string) {
  const invalid = () => new Error("Expected a bounded, intact stylesheet cache");
  const files = new Map<string, Buffer>();
  const sha = (data: string | Buffer) => createHash("sha256").update(data).digest("hex");
  const directory = (path: string) => {
    if (!lstatSync(path).isDirectory()) throw invalid();
    return readdirSync(path);
  };
  const read = (name: string, limit: number) => {
    const file = join(root, name);
    const stat = lstatSync(file);
    if (!stat.isFile() || stat.size > limit) throw invalid();
    const data = readFileSync(file);
    if (data.length !== stat.size) throw invalid();
    files.set(name, data);
    return data;
  };
  if (directory(root).sort().join(",") !== "blobs,entries") throw invalid();
  const entries = directory(join(root, "entries"));
  const blobs = new Set(directory(join(root, "blobs")));
  if (
    !entries.length ||
    entries.length > 32 + 96 + runtimeResourceBudget.count ||
    blobs.size > entries.length
  )
    throw invalid();
  let sheets = 0,
    fonts = 0,
    fontBytes = 0,
    runtime = 0,
    runtimeBytes = 0;
  const kinds = new Map<string, string>();
  for (const name of entries) {
    if (!/^[a-f0-9]{64}\.json$/.test(name)) throw invalid();
    const metadata = read("entries/" + name, 65536);
    let entry;
    try {
      entry = JSON.parse(metadata.toString("utf8"));
    } catch {
      throw invalid();
    }
    if (
      entry?.version !== 1 ||
      !Number.isInteger(entry.status) ||
      entry.status < 200 ||
      entry.status > 299 ||
      typeof entry.url !== "string" ||
      !/^https?:\/\//.test(entry.url) ||
      name !== sha("remote-resource-v1\n" + entry.url) + ".json" ||
      (typeof entry.contentType !== "string" && entry.contentType != null) ||
      typeof entry.sha256 !== "string" ||
      !/^[a-f0-9]{64}$/.test(entry.sha256)
    )
      throw invalid();
    const mime = (entry.contentType ?? "").split(";")[0].trim().toLowerCase();
    const signature = fontSignatures.get(mime);
    const isRuntime = signature === undefined && mime !== "text/css";
    const limit = isRuntime
      ? runtimeResourceBudget.bytes
      : signature === undefined
        ? 1024 * 1024
        : 4 * 1024 * 1024;
    if (!isRuntime && entry.status !== 200) throw invalid();
    if (isRuntime) {
      if (++runtime > runtimeResourceBudget.count) throw invalid();
    } else if (signature === undefined) {
      if (++sheets > 32) throw invalid();
    } else if (
      ++fonts > 96 ||
      !directFontUrl(entry.url) ||
      entry.finalUrl !== entry.url ||
      entry.accessControlAllowOrigin !== "*"
    )
      throw invalid();
    const blob = "blobs/" + entry.sha256;
    let data = files.get(blob);
    if (!data) {
      if (!blobs.delete(entry.sha256)) throw invalid();
      data = read(blob, limit);
      if (sha(data) !== entry.sha256) throw invalid();
      kinds.set(blob, mime);
    }
    if (kinds.get(blob) !== mime || data.length > limit) throw invalid();
    if (isRuntime) {
      // Like fonts, the runtime loader budgets each URL, including aliases of a shared blob.
      runtimeBytes += data.length;
      if (entry.bytes !== data.length || runtimeBytes > runtimeResourceBudget.totalBytes)
        throw invalid();
    } else if (signature !== undefined) {
      // The remote loader budgets each URL, including aliases of a shared blob.
      fontBytes += data.length;
      if (
        entry.bytes !== data.length ||
        data.length < 12 ||
        data.readUInt32BE(0) !== signature ||
        fontBytes > 24 * 1024 * 1024
      )
        throw invalid();
    }
  }
  if (blobs.size) throw invalid();
  const hash = createHash("sha256");
  for (const name of [...files.keys()].sort()) {
    const data = files.get(name)!;
    hash.update(JSON.stringify([name, data.length])).update(data);
  }
  return {
    hash: hash.digest("hex"),
    stage(home: string) {
      const target = join(home, "stylesheet-cache");
      mkdirSync(target);
      for (const dir of ["entries", "blobs"]) mkdirSync(join(target, dir));
      for (const [name, data] of files) writeFileSync(join(target, name), data, { flag: "wx" });
      return target;
    },
  };
}

export type ReplayEnvironment = {
  stylesheetCache?: ReturnType<typeof stylesheetSnapshot>;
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
  ["execution-input-missing: a document script could not be executed", "script-execution"],
  [
    "execution-input-missing: the offline document script package could not be verified",
    "script-origin",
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
    "execution-proof-missing: shadow tree omitted from the selected document",
    "shadow-tree-omitted",
  ],
  [
    "execution-input-missing: runtime document additions have unresolved resources",
    "runtime-leaf-resources",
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
  // New CLI reports identify the first failure independently from guest
  // paths or diagnostic wording. Only legacy reports need the prefixes below.
  if (
    reason.startsWith(scriptEvidence) &&
    evidence &&
    typeof evidence === "object" &&
    "primaryScriptBlocker" in evidence
  ) {
    const primary = evidence.primaryScriptBlocker;
    if (
      typeof primary === "string" &&
      "scriptBlockers" in evidence &&
      scriptBlockers(primary, evidence.scriptBlockers)
    )
      return primary;
    return;
  }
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

const scriptClasses = new Set([
  "script-origin",
  "script-file",
  "script-import-map",
  "script-order",
]);

// Treat the full set as one combination, separate from primary failure counts.
// Older executables have no inventory. Never infer a singleton from prose.
export function scriptBlockers(primary: unknown, values: unknown): string[] | undefined {
  if (
    typeof primary !== "string" ||
    !Array.isArray(values) ||
    values.length > scriptClasses.size ||
    !values.includes(primary) ||
    new Set(values).size !== values.length ||
    !values.every((value) => scriptClasses.has(value))
  )
    return;
  return [...values].sort();
}

export function recordScriptGroup(counts: Map<string, number>, primary: unknown, values: unknown) {
  const key = scriptBlockers(primary, values)?.join("+");
  if (key) counts.set(key, (counts.get(key) ?? 0) + 1);
}

// Revalidate saved rows too. A retry is diagnostic evidence only.
export function rectangleTrace(value: unknown) {
  if (!value || typeof value !== "object" || Array.isArray(value)) return;
  const t = value as Record<string, any>;
  const {
    requestedSites,
    snapshots,
    replies,
    confirmedSites,
    nonFiniteAnswers,
    probeSucceeded,
    unresolvedSiteSnapshots,
    traceTruncated,
    layoutIssues,
  } = t;
  const allowed = new Set([
    "display",
    "absent-box",
    "text-wrap",
    "table-column",
    "non-finite-box",
    "intrinsic-size",
    "unmodeled-style",
    "unresolved-style",
    "other",
  ]);
  const count = (v: number) => Number.isSafeInteger(v) && v >= 0;
  if (
    !Array.isArray(layoutIssues) ||
    layoutIssues.length > allowed.size ||
    new Set(layoutIssues).size !== layoutIssues.length ||
    !layoutIssues.every((issue) => allowed.has(issue)) ||
    ![requestedSites, snapshots, replies, confirmedSites, unresolvedSiteSnapshots].every(count) ||
    !requestedSites ||
    requestedSites > 256 ||
    snapshots > 6 ||
    replies > snapshots ||
    confirmedSites > requestedSites ||
    unresolvedSiteSnapshots > requestedSites * snapshots ||
    !(nonFiniteAnswers === null || count(nonFiniteAnswers)) ||
    typeof probeSucceeded !== "boolean" ||
    typeof traceTruncated !== "boolean"
  )
    return;
  // Older reports lack this extension. Accept it only as a coherent set
  // and never export arbitrary fields supplied by a runtime report.
  const { unresolvedDependentSnapshots, rectangleMisses } = t;
  const extended = unresolvedDependentSnapshots !== undefined || rectangleMisses !== undefined;
  if (
    extended &&
    (!count(unresolvedDependentSnapshots) ||
      unresolvedDependentSnapshots > snapshots ||
      (requestedSites === 256 && unresolvedDependentSnapshots > 0))
  )
    return;
  let misses = null;
  if (extended && rectangleMisses !== null) {
    if (!rectangleMisses || typeof rectangleMisses !== "object" || Array.isArray(rectangleMisses))
      return;
    const { layoutLimit, noReply, missingBox } = rectangleMisses;
    if (
      ![layoutLimit, noReply, missingBox].every(count) ||
      layoutLimit + noReply + missingBox > 128
    )
      return;
    misses = { layoutLimit, noReply, missingBox };
  }
  return {
    ...(extended ? { unresolvedDependentSnapshots, rectangleMisses: misses } : {}),
    requestedSites,
    snapshots,
    replies,
    confirmedSites,
    nonFiniteAnswers,
    probeSucceeded,
    unresolvedSiteSnapshots,
    traceTruncated,
    layoutIssues,
  };
}

// Count each blocked case once, even if the same site was read repeatedly.
// A missing rectangle may accompany an unrelated script exception.
export function recordRectangleGroup(counts: Map<string, number>, row: Record<string, unknown>) {
  if (
    row.execution !== "blocked" ||
    row.reason !== "execution-input-missing" ||
    row.executionCause !== "script-execution"
  )
    return;
  const trace = rectangleTrace(row.rectangleRetry);
  const misses = trace?.rectangleMisses;
  if (!misses) return;
  const keys = Object.entries(misses)
    .filter(([, n]) => n > 0)
    .map(([k]) => k);
  if (!keys.length) return;
  const key = keys.sort().join("+");
  counts.set(key, (counts.get(key) ?? 0) + 1);
}

// These describe co-occurring structures in a rejected snapshot. They do
// not identify a culprit or establish that any mutation is safe.
const mutationKinds = new Set([
  "script",
  "style",
  "link",
  "control",
  "graphics",
  "fallback",
  "other",
  "clone",
  "fragment",
  "detached",
  "removed",
  "reinserted",
  "shadow",
]);

export function recordMutationGroup(counts: Map<string, number>, row: Record<string, unknown>) {
  const values = row.mutationPattern;
  if (
    row.execution !== "blocked" ||
    row.reason !== "execution-proof-missing" ||
    row.executionCause !== "unproven-document-mutation" ||
    !Array.isArray(values) ||
    !values.length ||
    values.length > mutationKinds.size ||
    new Set(values).size !== values.length ||
    !values.every((value) => mutationKinds.has(value))
  )
    return;
  const key = [...values].sort().join("+");
  counts.set(key, (counts.get(key) ?? 0) + 1);
}

// Validate the worker's time-state contract again at the report boundary.
// A successful exit cannot establish which other times were available.
export function timeLimitGroup(row: Record<string, any>) {
  const { timeEvidence: t, offeredTimes: times, state, truncatedStates } = row;
  if (
    t?.maxStates !== 8 ||
    t.horizonMs !== 10000 ||
    typeof t.capped !== "boolean" ||
    typeof t.beyondHorizon !== "boolean" ||
    truncatedStates !== (t.capped || t.beyondHorizon) ||
    !Array.isArray(times) ||
    !times.length ||
    times.length > t.maxStates ||
    (t.capped && times.length !== t.maxStates) ||
    times[0] !== t.settleMs
  )
    return "missing";
  for (const [i, ms] of times.entries()) {
    if (
      !Number.isSafeInteger(ms) ||
      ms < 0 ||
      ms - t.settleMs > t.horizonMs ||
      (i > 0 && ms <= times[i - 1])
    )
      return "missing";
  }
  if (state !== "combined" && !times.some((ms) => state === "time:" + ms)) return "missing";
  if (t.capped) return t.beyondHorizon ? "count+horizon" : "count";
  return t.beyondHorizon ? "horizon" : undefined;
}

// The selected cascade knows about failed imports and inactive media that
// cannot be inferred from the runtime request ledger.
export function stylesheetProblem(count: unknown) {
  if (typeof count !== "number" || !Number.isSafeInteger(count) || count < 0)
    return "stylesheet-evidence-missing";
  return count > 0 ? "unreadable-stylesheet" : undefined;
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
        "--omit-expansion-report",
        "--omit-static-fallback",
      ],
      {
        env: {
          PATH: process.env.PATH,
          HOME: home,
          DUI_OFFLINE: "1",
          DUI_REMOTE_CACHE: environment?.stylesheetCache?.stage(home),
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
      ...(cause
        ? {
            executionCause: cause,
            scriptBlockers: scriptBlockers(cause, summary.execution.evidence?.scriptBlockers),
          }
        : {}),
      component: summary.component,
      unknownSheetCount: summary.unknownSheetCount,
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
