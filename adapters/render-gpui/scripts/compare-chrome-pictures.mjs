#!/usr/bin/env node
// Compares the pictures dui paints with the pictures Chrome paints of the same models,
// without opening a window. Build the drawing tool first:
//   cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \
//     --target-dir adapters/render-gpui/target
//   node adapters/render-gpui/scripts/compare-chrome-pictures.mjs [--filter a,b] [--dir DIR]
//     [--width W --height H] [--line-height PX] [--color N] [--pixels N] [--json FILE]
//     [--out DIR] [--tool FILE]
// A pixel differs when its color is more than N (24) outside the range of the pixels next to
// it in the other picture, so antialiasing does not count. A picture is equal with at most
// --pixels (8) such pixels. Unresolved values have no picture to compare. The marks for them
// are off, because each renderer has its own. Motion stands at its start. The pictures stay
// in --out (target/chrome-pictures), in {dui,chrome}. --tool is the built drawing tool.

import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { Worker, isMainThread, parentPort, workerData } from "node:worker_threads";
import { fileURLToPath } from "node:url";
import { adapterRoot, drawInChrome, jobList, option, prepareModels, run } from "./chrome-models.mjs";
import { readPng } from "./png.mjs";

const out = path.resolve(option("--out", path.join(adapterRoot, "target/chrome-pictures")));

/// The pixels of `a` that are outside what is around the same place in `b`.
function outside(a, b, limit, mark) {
  const { width, height } = a;
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      const at = y * width + x;
      const pa = at * a.channels;
      const pb = at * b.channels;
      let same = true;
      for (let c = 0; c < 3; c += 1) same &&= a.pixels[pa + c] === b.pixels[pb + c];
      if (same) continue;
      for (let c = 0; c < 3 && !mark[at]; c += 1) {
        let low = 255;
        let high = 0;
        for (let ny = Math.max(0, y - 1); ny <= Math.min(height - 1, y + 1); ny += 1) {
          for (let nx = Math.max(0, x - 1); nx <= Math.min(width - 1, x + 1); nx += 1) {
            const value = b.pixels[(ny * width + nx) * b.channels + c];
            low = Math.min(low, value);
            high = Math.max(high, value);
          }
        }
        const value = a.pixels[pa + c];
        if (value < low - limit || value > high + limit) mark[at] = 1;
      }
    }
  }
}

function compare(name, limit) {
  const report = JSON.parse(fs.readFileSync(path.join(out, "dui", `${name}.png.json`), "utf8"));
  const reported = (report.unrenderable ?? []).map((issue) => `${issue.property}: ${issue.reason}`);
  if (report.error) return { name, pixels: -1, text: `dui: ${report.error}`, reported };
  const undrawn = JSON.parse(fs.readFileSync(path.join(out, "chrome", `${name}.png.json`), "utf8"));
  try {
    const dui = readPng(path.join(out, "dui", `${name}.png`));
    const chrome = readPng(path.join(out, "chrome", `${name}.png`));
    if (dui.width !== chrome.width || dui.height !== chrome.height) throw new Error("the sizes differ");
    const mark = new Uint8Array(dui.width * dui.height);
    outside(dui, chrome, limit, mark);
    outside(chrome, dui, limit, mark);
    let pixels = 0;
    let [left, top, right, bottom] = [dui.width, dui.height, -1, -1];
    mark.forEach((set, at) => {
      if (!set) return;
      const [x, y] = [at % dui.width, Math.floor(at / dui.width)];
      pixels += 1;
      [left, top] = [Math.min(left, x), Math.min(top, y)];
      [right, bottom] = [Math.max(right, x), Math.max(bottom, y)];
    });
    const text = pixels ? `${pixels} pixels in ${right - left + 1}x${bottom - top + 1} at ${left},${top}` : "";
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
    run(path.resolve(option("--tool", path.join(adapterRoot, "target/debug/draw-models"))), [jobList(out, "dui", names, ".png")]),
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
  console.log(`${rows.filter(equal).length} of ${rows.length} pictures are equal to Chrome's`);
}
