// One watcher process per arm, on a scratch copy of pinned shadcn-admin.
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { spawn, execFileSync } from "node:child_process";
import {
  ABSENT_MESSAGE,
  DEPENDENCY_FILE,
  FIXTURE_REVISION,
  TITLE_FILE,
  canonicalText,
  diagnosticView,
  diagnosticsOf,
  duplicateCount,
  historicalHits,
  judge,
  messageCount,
} from "./score.mjs";

const project = process.env.ADMIN_PROJECT;
const binary = process.env.ADMIN_BINARY;
const arm = process.env.ARM;
const root = process.env.ADMIN_OUT;
if (!project || !binary || !arm || !root) {
  throw new Error("ADMIN_PROJECT, ADMIN_BINARY, ARM, and ADMIN_OUT are required");
}
const home = path.join(root, "home", arm);
const evidenceDir = path.join(root, "evidence");
const needle = ">Access Forbidden<";
const firstTitle = ">Trace 1440 01<";
const secondTitle = ">Trace 1440 02<";
const importLine = `import "${ABSENT_MESSAGE}";`;

fs.mkdirSync(home, { recursive: true });
fs.mkdirSync(evidenceDir, { recursive: true });

function sha256(bytes) {
  return crypto.createHash("sha256").update(bytes).digest("hex");
}

function withoutDiagnostics(model) {
  const copy = structuredClone(model);
  delete copy.diagnostics;
  return copy;
}

function summarize(model) {
  const diagnostics = diagnosticsOf(model);
  const text = canonicalText(model);
  return {
    hash: sha256(Buffer.from(text)),
    withoutDiagnosticsHash: sha256(Buffer.from(canonicalText(withoutDiagnostics(model)))),
    canonicalBytes: Buffer.byteLength(text),
    diagnosticCount: diagnostics.length,
    diagnostics: diagnostics.map(diagnosticView),
  };
}

function diffPaths(left, right, prefix, found, limit) {
  if (found.length >= limit) return;
  if (Array.isArray(left) || Array.isArray(right)) {
    if (!Array.isArray(left) || !Array.isArray(right) || JSON.stringify(left) !== JSON.stringify(right)) {
      if (!Array.isArray(left) || !Array.isArray(right) || left.length !== right.length) {
        found.push({
          path: prefix,
          left: Array.isArray(left) ? left.length : typeof left,
          right: Array.isArray(right) ? right.length : typeof right,
        });
        return;
      }
      left.forEach((item, index) => diffPaths(item, right[index], `${prefix}[${index}]`, found, limit));
    }
    return;
  }
  if (left && right && typeof left === "object" && typeof right === "object") {
    for (const key of [...new Set([...Object.keys(left), ...Object.keys(right)])].sort()) {
      diffPaths(left[key], right[key], prefix ? `${prefix}.${key}` : key, found, limit);
    }
    return;
  }
  if (left !== right) found.push({ path: prefix, left, right });
}

function compare(left, right) {
  const leftText = canonicalText(left);
  const rightText = canonicalText(right);
  const equal = leftText === rightText;
  const paths = [];
  if (!equal) diffPaths(JSON.parse(leftText), JSON.parse(rightText), "", paths, 12);
  return {
    equal,
    leftHash: sha256(Buffer.from(leftText)),
    rightHash: sha256(Buffer.from(rightText)),
    withoutDiagnosticsEqual: canonicalText(withoutDiagnostics(left)) === canonicalText(withoutDiagnostics(right)),
    paths,
  };
}

function runCapture(args) {
  return execFileSync(binary, args, {
    env: { ...process.env, HOME: home, DUI_CHROMIUM: "/unavailable" },
    encoding: "utf8",
    maxBuffer: 512 * 1024 * 1024,
  });
}

function runModel() {
  return JSON.parse(runCapture(["model", project, "src/main.tsx"]));
}

function runMap() {
  const report = JSON.parse(runCapture(["map", project, "--entry", "src/main.tsx"]));
  const file = path.join(report.output, "source-model.json");
  const bytes = fs.readFileSync(file);
  return { output: report.output, fileSha256: sha256(bytes), model: JSON.parse(bytes.toString("utf8")) };
}

function observation(watcher, fresh, hot) {
  const compared = compare(watcher, fresh);
  const watcherDiagnostics = diagnosticsOf(watcher);
  const freshDiagnostics = diagnosticsOf(fresh);
  return {
    equal: compared.equal,
    withoutDiagnosticsEqual: compared.withoutDiagnosticsEqual,
    paths: compared.paths,
    watcherHash: compared.leftHash,
    freshHash: compared.rightHash,
    watcherDiagnostics: watcherDiagnostics.length,
    freshDiagnostics: freshDiagnostics.length,
    watcherHistorical: historicalHits(watcherDiagnostics),
    freshHistorical: historicalHits(freshDiagnostics),
    watcherDuplicates: duplicateCount(watcherDiagnostics),
    freshDuplicates: duplicateCount(freshDiagnostics),
    reusedFiles: hot?.reusedFiles ?? null,
    parsedFiles: hot?.parsedFiles ?? null,
    changedFiles: hot?.changedFiles ?? null,
    absentWatcher: messageCount(watcherDiagnostics, ABSENT_MESSAGE),
    absentFresh: messageCount(freshDiagnostics, ABSENT_MESSAGE),
    dependencyPresent: fs.existsSync(path.join(project, DEPENDENCY_FILE)),
    forbiddenMatches: fs.readFileSync(forbiddenAbs).equals(forbiddenOriginal),
  };
}

const forbiddenAbs = path.join(project, TITLE_FILE);
const dependencyAbs = path.join(project, DEPENDENCY_FILE);
const forbiddenOriginal = fs.readFileSync(forbiddenAbs);
let server;

function restoreFixture() {
  fs.writeFileSync(forbiddenAbs, forbiddenOriginal);
  if (fs.existsSync(dependencyAbs)) fs.rmSync(dependencyAbs);
}

function insertImport(text) {
  const lines = text.split("\n");
  let at = 0;
  while (at < lines.length) {
    const line = lines[at].trim();
    if (line === "" || line.startsWith("//") || line.startsWith("/*") || line.includes("use client")) {
      at += 1;
      continue;
    }
    break;
  }
  lines.splice(at, 0, importLine);
  return lines.join("\n");
}

const evidence = {
  role: "invalidation-import-replay",
  measuredOn: new Date().toISOString(),
  arm,
  project,
  binary,
  binarySha256: sha256(fs.readFileSync(binary)),
  revision: process.env.ADMIN_REVISION ?? null,
  phases: {},
  failure: null,
  restored: false,
};

function save() {
  fs.writeFileSync(path.join(evidenceDir, `${arm}.json`), `${JSON.stringify(evidence, null, 2)}\n`);
}

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

async function readSnapshot(url) {
  const response = await fetch(`${url}/api/source-model`);
  if (!response.ok) throw new Error(`snapshot ${response.status}`);
  return response.json();
}

async function waitRevision(url, previous, timeoutMs) {
  const deadline = Date.now() + timeoutMs;
  let snapshot;
  while (Date.now() < deadline) {
    snapshot = await readSnapshot(url);
    if (snapshot.model && snapshot.revision !== previous) return snapshot;
    await sleep(200);
  }
  throw new Error(`watcher revision stayed ${previous}`);
}

function record(phase, watcherModel, freshModel, hot) {
  const obs = observation(watcherModel, freshModel, hot);
  const verdict = judge(arm, phase, obs);
  const freshSummary = summarize(freshModel);
  const watcherSummary = summarize(watcherModel);
  evidence.phases[phase] = {
    pass: verdict.pass,
    reasons: verdict.reasons,
    hash: { watcher: obs.watcherHash, fresh: obs.freshHash },
    canonicalBytes: { watcher: watcherSummary.canonicalBytes, fresh: freshSummary.canonicalBytes },
    equal: obs.equal,
    withoutDiagnosticsEqual: obs.withoutDiagnosticsEqual,
    diagnostics: { watcher: obs.watcherDiagnostics, fresh: obs.freshDiagnostics },
    historical: { watcher: obs.watcherHistorical, fresh: obs.freshHistorical },
    duplicates: { watcher: obs.watcherDuplicates, fresh: obs.freshDuplicates },
    absent: { watcher: obs.absentWatcher, fresh: obs.absentFresh },
    reusedFiles: obs.reusedFiles,
    parsedFiles: obs.parsedFiles,
    changedFiles: obs.changedFiles,
    paths: obs.paths,
    freshDiagnostics: freshSummary.diagnostics,
    watcherDiagnostics: watcherSummary.diagnostics,
  };
  save();
  if (!verdict.pass) throw new Error(`${phase} failed: ${verdict.reasons.join("; ")}`);
}

async function main() {
  if (arm !== "stock" && arm !== "replay") throw new Error(`unknown arm ${arm}`);
  if (!forbiddenOriginal.includes(Buffer.from(needle))) throw new Error("forbidden.tsx needle missing");
  if (evidence.revision !== FIXTURE_REVISION) throw new Error(`fixture revision ${evidence.revision}`);
  save();

  const baseMap = runMap();
  const baseFresh = runModel();
  if (canonicalText(baseMap.model) !== canonicalText(baseFresh)) throw new Error("base dui map and dui model differ");
  evidence.mapFileSha256 = baseMap.fileSha256;

  const hotEdits = [];
  let stdout = "";
  let stderr = "";
  server = spawn(binary, ["serve", baseMap.output], {
    env: {
      ...process.env,
      HOME: home,
      DUI_CHROMIUM: "/unavailable",
      DUI_HOT_TIMING: "1",
      DUI_INVALIDATION_LANE: "full",
    },
    stdio: ["ignore", "pipe", "pipe"],
  });
  server.stdout.on("data", (chunk) => {
    stdout += chunk.toString();
  });
  server.stderr.on("data", (chunk) => {
    stderr += chunk.toString();
    let endl;
    while ((endl = stderr.indexOf("\n")) >= 0) {
      const line = stderr.slice(0, endl);
      stderr = stderr.slice(endl + 1);
      try {
        const event = JSON.parse(line);
        if (event.kind === "hot-edit") hotEdits.push(event);
      } catch {
        /* server logs are not all JSON */
      }
    }
  });
  let url;
  for (let i = 0; i < 400 && !url; i += 1) {
    url = stdout.match(/http:\/\/127\.0\.0\.1:\d+/)?.[0];
    if (!url) await sleep(50);
  }
  if (!url) throw new Error(`serve URL missing: ${stdout.slice(-400)}`);
  let ready;
  const readyDeadline = Date.now() + 180000;
  while (Date.now() < readyDeadline) {
    ready = await readSnapshot(url);
    if (ready.watch?.status === "ready" && ready.model) break;
    await sleep(200);
  }
  if (ready?.watch?.status !== "ready" || !ready.model) {
    throw new Error(`watcher did not become ready: ${JSON.stringify(ready?.watch ?? null)}`);
  }
  record("base", ready.model, baseFresh, null);
  evidence.phases.base.revision = ready.revision;
  evidence.phases.base.mapFileSha256 = baseMap.fileSha256;
  save();

  const edits = [
    ["title", firstTitle, needle],
    ["repeat", secondTitle, firstTitle],
    ["restoreTitle", needle, secondTitle],
  ];
  let current = ready;
  for (const [phase, nextText, previousText] of edits) {
    const before = fs.readFileSync(forbiddenAbs, "utf8");
    if (!before.includes(previousText)) throw new Error(`${phase} previous text missing`);
    const edited = before.replace(previousText, nextText);
    if (edited === before) throw new Error(`${phase} did not change the title`);
    const seen = hotEdits.length;
    fs.writeFileSync(forbiddenAbs, edited);
    current = await waitRevision(url, current.revision, 120000);
    const hot = hotEdits.slice(seen).at(-1) ?? null;
    record(phase, current.model, runModel(), hot);
  }

  const withImport = insertImport(fs.readFileSync(forbiddenAbs, "utf8"));
  if (!withImport.includes(importLine) || withImport.includes(`${importLine}\n${importLine}`)) {
    throw new Error("import insertion failed");
  }
  let seen = hotEdits.length;
  fs.writeFileSync(forbiddenAbs, withImport);
  current = await waitRevision(url, current.revision, 120000);
  record("unresolvedAdded", current.model, runModel(), hotEdits.slice(seen).at(-1) ?? null);

  fs.mkdirSync(path.dirname(dependencyAbs), { recursive: true });
  seen = hotEdits.length;
  fs.writeFileSync(dependencyAbs, "export {};\n");
  current = await waitRevision(url, current.revision, 180000);
  record("dependencyAppears", current.model, runModel(), hotEdits.slice(seen).at(-1) ?? null);

  seen = hotEdits.length;
  fs.writeFileSync(forbiddenAbs, forbiddenOriginal);
  current = await waitRevision(url, current.revision, 120000);
  record("importRemoved", current.model, runModel(), hotEdits.slice(seen).at(-1) ?? null);

  seen = hotEdits.length;
  const revisionBeforeDelete = current.revision;
  fs.rmSync(dependencyAbs);
  const deleteDeadline = Date.now() + (arm === "stock" ? 180000 : 30000);
  while (Date.now() < deleteDeadline) {
    const snapshot = await readSnapshot(url);
    if (snapshot.model && snapshot.revision !== revisionBeforeDelete) {
      current = snapshot;
      break;
    }
    await sleep(200);
  }
  if (arm === "stock" && current.revision === revisionBeforeDelete) {
    throw new Error("deleting the dependency did not publish");
  }
  record("fixtureRestored", current.model, runModel(), hotEdits.slice(seen).at(-1) ?? null);
}

main().catch((error) => {
  evidence.failure = String(error && error.stack ? error.stack : error);
}).finally(() => {
  try {
    restoreFixture();
    evidence.restored = fs.readFileSync(forbiddenAbs).equals(forbiddenOriginal) && !fs.existsSync(dependencyAbs);
  } catch (error) {
    evidence.failure = `${evidence.failure ?? ""}\nrestore failed: ${error}`;
    evidence.restored = false;
  }
  evidence.restoreCheck = {
    forbiddenSha256: sha256(fs.readFileSync(forbiddenAbs)),
    forbiddenOriginalSha256: sha256(forbiddenOriginal),
    dependencyPresent: fs.existsSync(dependencyAbs),
  };
  if (server && !server.killed) server.kill();
  save();
  const phases = Object.fromEntries(Object.entries(evidence.phases).map(([name, phase]) => [name, phase.pass]));
  console.log(JSON.stringify({ arm, failure: evidence.failure, restored: evidence.restored, phases }));
  process.exit(evidence.failure || !evidence.restored ? 1 : 0);
});
