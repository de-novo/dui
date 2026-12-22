#!/usr/bin/env node
// Runs every manifest cell proof and writes a machine-readable report. Workers
// capture separate process-owned windows; the exact-window capture path keeps
// concurrent runs independent.

import { spawn } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const adapterRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const manifestPath = path.join(adapterRoot, "fixtures/cells/manifest.json");
const manifest = JSON.parse(fs.readFileSync(manifestPath, "utf8"));
const concurrency = Math.max(1, Number(process.env.GPUI_PROOF_CONCURRENCY ?? "4"));
const filter = process.argv.includes("--filter") ? process.argv[process.argv.indexOf("--filter") + 1] : undefined;
const merge = process.argv.includes("--merge");
// Several properties can share one run: --filter style.fillRule=,style.paintOrder=
const filters = filter?.split(",").filter(Boolean);
const selectedCells = filters ? manifest.cells.filter((entry) => filters.some((part) => entry.cell.includes(part))) : manifest.cells;
const priorReportPath = path.join(adapterRoot, "target/cell-proof/report.json");
const prior = merge && fs.existsSync(priorReportPath) ? JSON.parse(fs.readFileSync(priorReportPath, "utf8")) : { passed: [], failed: [] };
const report = {
  count: manifest.cells.length,
  passed: merge ? prior.passed.filter((entry) => !selectedCells.some((item) => item.cell === entry.cell)) : [],
  failed: merge ? prior.failed.filter((entry) => !selectedCells.some((item) => item.cell === entry.cell)) : [],
};
let next = 0;
let completed = 0;

function writeReport(value) {
  const reportPath = path.join(adapterRoot, "target/cell-proof/report.json");
  const temporaryPath = `${reportPath}.tmp`;
  fs.mkdirSync(path.dirname(reportPath), { recursive: true });
  fs.writeFileSync(temporaryPath, `${JSON.stringify(value, null, 2)}\n`);
  fs.renameSync(temporaryPath, reportPath);
}

function runOne(entry) {
  return new Promise((resolve) => {
    const child = spawn(process.execPath, [path.join(adapterRoot, "scripts/check-cell.mjs"), "--cell", entry.cell], {
      encoding: "utf8",
    });
    let stdout = "";
    let stderr = "";
    child.stdout.on("data", (chunk) => (stdout += chunk));
    child.stderr.on("data", (chunk) => (stderr += chunk));
    child.on("close", (status) => resolve({ cell: entry.cell, status, stdout: stdout.trim(), stderr: stderr.trim() }));
  });
}

// macOS puts some windows behind the active application when several open at once, and a
// covered window never presents a frame. Start the workers one after another.
async function worker(index) {
  await new Promise((resolve) => setTimeout(resolve, index * 700));
  while (next < selectedCells.length) {
    const entry = selectedCells[next++];
    const item = await runOne(entry);
    if (item.status === 0) report.passed.push(item);
    else report.failed.push(item);
    completed += 1;
    console.log(`${item.status === 0 ? "pass" : "fail"} ${item.cell}`);
    writeReport({
      ...report,
      passedCount: report.passed.length,
      failedCount: report.failed.length,
      complete: completed === selectedCells.length,
    });
  }
}

await Promise.all(Array.from({ length: Math.min(concurrency, selectedCells.length) }, (_, index) => worker(index)));
const finalReport = { ...report, passedCount: report.passed.length, failedCount: report.failed.length, complete: true, concurrency, filter: filter ?? null, merged: merge };
writeReport(finalReport);
console.log(`cell proof: ${report.passed.length} passed, ${report.failed.length} failed, concurrency ${concurrency}`);
if (report.failed.length) process.exit(1);
