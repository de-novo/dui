// Times the parity expand.mjs candidate. Every sample calls expandCss, which calls transform.
// A stored declaration object is not read back as a timed sample.
import { createHash } from "node:crypto";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";

const root = dirname(new URL(import.meta.url).pathname);
const expandPath = join(root, "candidate-snapshot", "expand.mjs");
const candidateDir = join(root, "candidate-snapshot");
const css = {
  asymmetric: readFileSync(join(root, "fixture", "asymmetric", "built.css")),
  symmetric: readFileSync(join(root, "fixture", "symmetric", "built.css")),
};
const warmup = 2;
const samples = 11;

function sha256(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

function sides(report) {
  const padding = (report.declarations ?? []).filter((decl) => decl.property === "padding");
  return padding.map((decl) => ({
    important: decl.important,
    top: decl.value?.top ?? null,
    right: decl.value?.right ?? null,
    bottom: decl.value?.bottom ?? null,
    left: decl.value?.left ?? null,
  }));
}

const prepStart = process.hrtime.bigint();
const { expandCss } = await import(pathToFileURL(expandPath).href);
const modulePrepNanos = Number(process.hrtime.bigint() - prepStart);

function warmOrder(round) {
  return round % 2 === 0 ? ["asymmetric", "symmetric"] : ["symmetric", "asymmetric"];
}

const rows = [];
let sink = 0;
for (let round = 0; round < warmup + samples; round += 1) {
  const record = round < warmup ? "warmup" : "sample";
  warmOrder(round).forEach((fixture, slot) => {
    const started = process.hrtime.bigint();
    const report = expandCss(css[fixture]);
    const nanos = Number(process.hrtime.bigint() - started);
    sink += report.transformCalls ?? 0;
    rows.push({
      record,
      round,
      slot,
      arm: "library",
      fixture,
      stage: "expand-css-warm",
      nanos,
      version: report.version,
      packageName: report.packageName,
      binding: report.binding,
      transformCalls: report.transformCalls,
      lookupFile: report.lookupFile,
      declarationsMatchVisitor: report.declarationsMatchVisitor,
      executionId: report.executionId,
      warningCount: report.warningCount,
      cssSha256: report.cssSha256,
      sides: sides(report),
    });
  });
}

function cold(args, options) {
  const started = process.hrtime.bigint();
  const result = spawnSync(process.execPath, args, options);
  return {
    nanos: Number(process.hrtime.bigint() - started),
    status: result.status,
    stdout: result.stdout ?? "",
    stderr: result.stderr ?? "",
    error: result.error ? String(result.error) : null,
  };
}

const prepRows = [];
for (let index = 0; index < samples; index += 1) {
  const result = cold(
    [
      "--input-type=module",
      "-e",
      "const t0=process.hrtime.bigint(); await import('lightningcss'); const t1=process.hrtime.bigint(); process.stdout.write(JSON.stringify({importNanos:Number(t1-t0)}));",
    ],
    { cwd: candidateDir, encoding: "utf8" },
  );
  let parsed = null;
  try {
    parsed = JSON.parse(result.stdout);
  } catch {
    parsed = null;
  }
  prepRows.push({
    record: "sample",
    index,
    stage: "import-lightningcss",
    processNanos: result.nanos,
    importNanos: parsed?.importNanos ?? null,
    status: result.status,
    error: result.error,
    stderr: result.status === 0 ? "" : result.stderr.slice(0, 500),
  });
}

const coldRows = [];
for (let round = 0; round < samples; round += 1) {
  warmOrder(round).forEach((fixture, slot) => {
    const result = cold([expandPath], { cwd: candidateDir, input: css[fixture], encoding: "utf8" });
    let report = null;
    try {
      report = JSON.parse(result.stdout);
    } catch {
      report = null;
    }
    sink += report?.transformCalls ?? 0;
    coldRows.push({
      record: "sample",
      round,
      slot,
      arm: "library",
      fixture,
      stage: "node-expand-cold",
      nanos: result.nanos,
      status: result.status,
      error: result.error,
      stderr: result.status === 0 ? "" : result.stderr.slice(0, 500),
      version: report?.version ?? null,
      transformCalls: report?.transformCalls ?? null,
      lookupFile: report?.lookupFile ?? null,
      executionId: report?.executionId ?? null,
      declarationsMatchVisitor: report?.declarationsMatchVisitor ?? null,
      cssSha256: report?.cssSha256 ?? null,
      sides: report ? sides(report) : null,
    });
  });
}

const first = rows.find((row) => row.record === "sample");
process.stdout.write(
  `${JSON.stringify({
    modulePrepNanos,
    expandSha256: sha256(readFileSync(expandPath)),
    binding: first?.binding ?? null,
    sink,
    warm: rows,
    prep: prepRows,
    cold: coldRows,
  })}\n`,
);
