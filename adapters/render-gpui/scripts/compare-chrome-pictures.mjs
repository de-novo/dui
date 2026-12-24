#!/usr/bin/env node
// Compares the pictures dui paints with the pictures Chrome paints of the same models,
// without opening a window. Build the drawing tool first:
//   cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \
//     --target-dir adapters/render-gpui/target
//   node adapters/render-gpui/scripts/compare-chrome-pictures.mjs [--filter a,b] [--dir DIR]
//     [--width W --height H] [--line-height PX] [--color N] [--pixels N] [--json FILE]
//     [--out DIR] [--tool FILE] [--verdicts [FILE]]
// A pixel differs when its color is more than N (24) outside the range of the pixels next to
// it in the other picture, so antialiasing does not count. A picture is equal with at most
// --pixels (8) such pixels. A value that Chrome cannot draw is counted apart: its picture says
// nothing about dui's. Unresolved values have no picture to compare. The marks for them
// are off, because each renderer has its own. Motion stands at its start. The pictures stay
// in --out (target/chrome-pictures), in {dui,chrome}. --tool is the built drawing tool.
// --verdicts writes the verdict of each cell model into fixtures/picture-verdicts.json (or
// FILE), keeping the verdicts of models this run did not draw; it needs the options the file
// records (picture-verdicts.mjs) and the same Chrome.

import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { Worker, isMainThread, parentPort, workerData } from "node:worker_threads";
import { fileURLToPath } from "node:url";
import { execFileSync } from "node:child_process";
import { adapterRoot, drawInChrome, drawInDui, jobList, modelOrigins, option, prepareModels } from "./chrome-models.mjs";
import { VERDICT_OPTIONS, pictureVerdict, readVerdicts, verdictsPath, writeVerdicts } from "./picture-verdicts.mjs";
import { difference } from "./picture-diff.mjs";
import { readPng } from "./png.mjs";

const out = path.resolve(option("--out", path.join(adapterRoot, "target/chrome-pictures")));

function compare(name, limit) {
  const report = JSON.parse(fs.readFileSync(path.join(out, "dui", `${name}.png.json`), "utf8"));
  const reported = (report.unrenderable ?? []).map((issue) => `${issue.property}: ${issue.reason}`);
  if (report.error) return { name, pixels: -1, text: `dui: ${report.error}`, reported };
  const undrawn = JSON.parse(fs.readFileSync(path.join(out, "chrome", `${name}.png.json`), "utf8"));
  try {
    const dui = readPng(path.join(out, "dui", `${name}.png`));
    const chrome = readPng(path.join(out, "chrome", `${name}.png`));
    const { pixels, text } = difference(dui, chrome, limit);
    return { name, pixels, text, reported, ...(undrawn.length ? { undrawn } : {}) };
  } catch (error) {
    return { name, pixels: -1, text: String(error.message ?? error), reported };
  }
}

if (!isMainThread) {
  parentPort.postMessage(workerData.names.map((name) => compare(name, workerData.limit)));
} else {
  const names = prepareModels(out).filter((name) => !name.includes("--unresolved"));
  for (const side of ["dui", "chrome"]) fs.rmSync(path.join(out, side), { recursive: true, force: true });
  await Promise.all([
    drawInDui(jobList(out, "dui", names, ".png")),
    drawInChrome(jobList(out, "chrome", names, ".png"), "--pictures"),
  ]);
  const limit = Number(option("--color", "24"));
  const most = Number(option("--pixels", "8"));
  const threads = Math.max(1, Math.min(6, os.availableParallelism() - 2));
  const parts = Array.from({ length: threads }, (_, index) => names.filter((_, at) => at % threads === index));
  const rows = (await Promise.all(parts.filter((part) => part.length).map((part) => new Promise((resolve, reject) => {
    const worker = new Worker(fileURLToPath(import.meta.url), { argv: process.argv.slice(2), workerData: { names: part, limit } });
    worker.on("message", resolve);
    worker.on("error", reject);
  })))).flat().sort((a, b) => a.name.localeCompare(b.name));
  const equal = (row) => row.pixels >= 0 && row.pixels <= most;
  for (const row of rows) {
    if (row.undrawn) console.log(`${row.name.replace(/\.json$/, "")}\tnot drawn by the web renderer: ${row.undrawn.join("; ")}`);
    if (equal(row)) continue;
    const note = row.reported.length ? `\t(reported: ${row.reported.join("; ")})` : "";
    console.log(`${row.name.replace(/\.json$/, "")}\t${row.text}${note}`);
  }
  if (option("--json")) {
    fs.writeFileSync(option("--json"), `${JSON.stringify(rows.map((row) => ({ ...row, equal: equal(row) })))}\n`);
  }
  if (process.argv.includes("--verdicts")) recordVerdicts(rows, equal);
  const drawn = rows.filter((row) => !row.undrawn);
  console.log(`${rows.length - drawn.length} pictures hold a value that Chrome cannot draw`);
  console.log(`${drawn.filter(equal).length} of ${drawn.length} pictures are equal to Chrome's`);
}

/// Merges the verdicts of the cell models of this run into the verdict file.
function recordVerdicts(rows, equal) {
  const given = option("--verdicts");
  const file = given && !given.startsWith("--") ? path.resolve(given) : verdictsPath;
  const options = VERDICT_OPTIONS.filter((_, index) => index % 2 === 0);
  if (options.some((name, index) => option(name) !== VERDICT_OPTIONS[2 * index + 1]))
    throw new Error(`verdicts are recorded with ${VERDICT_OPTIONS.join(" ")}`);
  const chrome = execFileSync(process.env.DUI_CHROME, ["--version"], { encoding: "utf8" }).trim();
  const verdicts = readVerdicts(file);
  if (Object.keys(verdicts.pictures).length && verdicts.chrome !== chrome)
    throw new Error(`the verdicts were recorded with ${verdicts.chrome}, not ${chrome}`);
  verdicts.chrome = chrome;
  verdicts.options = VERDICT_OPTIONS;
  const cells = rows.filter((row) => modelOrigins.get(row.name) !== "pictures");
  for (const row of cells)
    verdicts.pictures[row.name.replace(/\.json$/, "")] = pictureVerdict(row, equal(row));
  writeVerdicts(verdicts, file);
  console.log(`wrote the verdicts of ${cells.length} cell pictures to ${path.relative(process.cwd(), file)}`);
}
