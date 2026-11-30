// Browserless selective-update check. This file never starts a browser.
// node reload-visible.mjs /absolute/path/to/dui [/absolute/path/to/renderer-geometry]
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { applyEdit, closeProject, createProject, TIMED_EDITS, WARMUP_EDITS } from "./pipeline.mjs";

const rendererDefault = fileURLToPath(new URL("../renderer-geometry/target/release/renderer-geometry", import.meta.url));

function nearestRank(values, fraction) {
  const sorted = [...values].sort((a, b) => a - b);
  const index = Math.ceil(fraction * sorted.length) - 1;
  return sorted[Math.min(sorted.length - 1, Math.max(0, index))];
}

export async function runBrowserless(dui, renderer) {
  const state = createProject(dui, renderer);
  const warmup = [];
  const samples = [];
  try {
    for (const edit of WARMUP_EDITS) warmup.push(await applyEdit(state, edit.screen, edit.width));
    for (const edit of TIMED_EDITS) samples.push(await applyEdit(state, edit.screen, edit.width));
  } finally {
    closeProject(state);
  }
  const replacement = samples.map((row) => row.replacementMs);
  return {
    kind: "replacement-only",
    browser: false,
    warmup: warmup.length,
    edits: samples.length,
    samples,
    medianReplacementMs: nearestRank(replacement, 0.5),
    p95ReplacementMs: nearestRank(replacement, 0.95),
    physicalDisplayScanout: null,
    note: "SVG string replacement only. No DOM, requestAnimationFrame, compositor surface, or display scanout.",
  };
}

const isMain = process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1];
if (isMain) {
  const dui = process.argv[2];
  const renderer = process.argv[3] || rendererDefault;
  const out = process.argv[4];
  if (!dui) {
    console.error("usage: node reload-visible.mjs DUI [RENDERER] [OUT.json]");
    process.exit(2);
  }
  const report = await runBrowserless(dui, renderer);
  const text = JSON.stringify(report);
  if (out) {
    mkdirSync(dirname(out), { recursive: true });
    writeFileSync(out, text);
  }
  console.log(JSON.stringify({
    edits: report.edits,
    medianReplacementMs: report.medianReplacementMs,
    p95ReplacementMs: report.p95ReplacementMs,
    browser: false,
  }));
}
