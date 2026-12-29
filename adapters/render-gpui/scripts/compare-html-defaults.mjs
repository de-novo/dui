#!/usr/bin/env node
// Compares HTML pages without styles as dui draws them (map, expand, layout, paint) with
// Chrome's pictures of the same pages: the default look of every element and form control.
// The pages are fixtures/html-defaults/pages.tsv. Build both tools first:
//   cargo build --locked -p dui
//   cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \
//     --target-dir adapters/render-gpui/target
//   node adapters/render-gpui/scripts/compare-html-defaults.mjs [--filter a,b] [--pages FILE]
//     [--width W --height H] [--color N] [--pixels N] [--json FILE] [--out DIR]
//     [--dui FILE] [--tool FILE] [--assets DIR]
// `--assets DIR` copies the folder DIR next to the pages, for pages that load its files, such
// as the fonts of fixtures/page-fonts/pages.tsv.
// A page with a fourth column, a time in ms, moves: both sides are drawn as they stand that long
// after the page appears.
// Pictures are compared as in the gpui-pictures Rust example. A page that differs is printed with
// what dui reports as not drawn, or with "not reported" when it says nothing.

import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { adapterRoot, drawInDui, option, repoRoot, run, preferCachedChrome } from "./chrome-models.mjs";
import { difference } from "./picture-diff.mjs";
import { readPng } from "./png.mjs";

const out = path.resolve(option("--out", path.join(adapterRoot, "target/html-defaults")));
const dui = path.resolve(option("--dui", path.join(repoRoot, "target/debug/dui")));
const source = path.resolve(option("--pages", path.join(adapterRoot, "fixtures/html-defaults/pages.tsv")));
const [width, height] = [option("--width", "390"), option("--height", "260")];
const filters = option("--filter")?.split(",").filter(Boolean);
/// The environment of the headless Chrome that draws the pages. It makes small text no smaller
/// than 6 px, where the Chrome of a Mac, which dui follows, stops at 9 or 10 px by its language.
const environment = { language: "en-US", fontMinimums: { hardPx: 0, logicalPx: 6 } };
const threads = Math.max(1, Math.min(6, os.availableParallelism() - 2));

const plain = (text) => text.replace(/\\([nt\\])/g, (_, letter) => ({ n: "\n", t: "\t", "\\": "\\" })[letter]);
const pages = fs.readFileSync(source, "utf8").split("\n")
  .filter((line) => line && !line.startsWith("#"))
  .map((line) => line.split("\t"))
  .filter(([name]) => !filters || filters.some((part) => name.includes(part)));

/// The moment a page is drawn at, or nothing for a page that stands still.
const moment = (page) => (page[3] ? Number(page[3]) : undefined);

/// Runs `work` for every item, a few at a time.
async function each(items, count, work) {
  let next = 0;
  await Promise.all(Array.from({ length: count }, async (_, index) => {
    while (next < items.length) await work(items[next++], index);
  }));
}

const folder = (name) => path.join(out, name);
fs.rmSync(out, { recursive: true, force: true });
for (const name of ["project/pages", "home", "models", "dui", "chrome"]) fs.mkdirSync(folder(name), { recursive: true });
const assets = option("--assets");
if (assets) fs.cpSync(path.resolve(assets), folder(`project/pages/${path.basename(assets)}`), { recursive: true });
for (const [name, body, attributes] of pages) {
  fs.writeFileSync(folder(`project/pages/${name}.html`),
    `<!DOCTYPE html>\n<html ${attributes ?? ""}><head><title>${name}</title></head><body>${plain(body)}</body></html>\n`);
}

async function drawPages() {
  fs.writeFileSync(folder("inputs.json"), JSON.stringify({ defaultState: "chrome", states: { chrome: { environment } } }));
  const env = { ...process.env, HOME: folder("home") };
  const map = spawnSync(dui, ["map", folder("project"), "--html-dir", "pages"], { env, encoding: "utf8", maxBuffer: 1 << 28 });
  const file = path.join(JSON.parse(map.stdout).output ?? "", "source-model.json");
  if (!fs.existsSync(file)) throw new Error(`dui map: ${map.stdout}${map.stderr}`);
  // The painter reads archived files, such as fonts and images, next to the model it draws.
  for (const asset of fs.readdirSync(path.dirname(file)).filter((name) => name.startsWith("asset-"))) {
    fs.copyFileSync(path.join(path.dirname(file), asset), folder(`models/${asset}`));
  }
  await each(pages, threads, async (page) => {
    const [name] = page;
    const target = folder(`models/${name}.json`);
    const at = moment(page) === undefined ? [] : ["--at-time", String(moment(page))];
    await run(dui, ["expand", file, "--screen", `route:/pages/${name}.html`, "--width", width, "--height", height,
      "--inputs", folder("inputs.json"), "--out", target, "--omit-expansion-report", ...at], { env }).catch((error) => console.error(`${name}: ${error.message}`));
  });
  fs.writeFileSync(folder("dui.tsv"), pages
    .map(([name]) => [folder(`models/${name}.json`), folder(`dui/${name}.png`), width, height].join("\t")).join("\n"));
  await drawInDui(folder("dui.tsv"));
}

/// Puts the marquee of a page where it stands after `ms`. Chrome runs each round as an
/// animation of its own, which starts when the one before it ends.
async function stopMarquee(send, frame, started, ms) {
  let left = ms;
  for (let round = 0; ; round++) {
    const { id, source } = started[round];
    const animations = [id];
    await send("Animation.setPaused", { animations, paused: true });
    // The pause takes hold with the next frame.
    await frame();
    if (left > source.duration) {
      await send("Animation.seekAnimations", { animations, currentTime: source.duration });
      await send("Animation.setPaused", { animations, paused: false });
      for (let tries = 0; tries < 10 && started.length === round + 1; tries++) await frame();
      if (started.length > round + 1) {
        left -= source.duration;
        continue;
      }
    }
    await send("Animation.seekAnimations", { animations, currentTime: left });
    await send("Animation.setPaused", { animations, paused: true });
    return;
  }
}

/// Chrome moves the bar of `<progress>` once in this many ms.
const progressStep = 125;

/// Stops a page `ms` after it appeared. A marquee is an animation that DevTools can put at its
/// time. The bar of `<progress>` follows the clock of the page: the clock is stopped, the page
/// is built again so that the bar starts now, and the clock goes on step by step, however busy
/// the computer is.
async function stopAt(chrome, page, started, ms) {
  const send = (method, params) => chrome.send(method, params, page.sessionId);
  const frame = () => chrome.screenshot(page);
  await frame();
  if (started.length) return stopMarquee(send, frame, started, ms);
  await send("Emulation.setVirtualTimePolicy", { policy: "pause" });
  await chrome.evaluate(page, "{ document.body.innerHTML = document.body.innerHTML }", true);
  await frame();
  for (let left = ms; left > 0; left -= progressStep) {
    await new Promise((resolve, reject) => {
      chrome.once("Emulation.virtualTimeBudgetExpired", page.sessionId, resolve);
      const budget = Math.min(left, progressStep);
      send("Emulation.setVirtualTimePolicy", { policy: "advance", budget }).catch(reject);
    });
    await frame();
  }
}

async function drawInChrome() {
  preferCachedChrome();
  const { ChromeCdp } = await import(pathToFileURL(path.join(repoRoot, "adapters/render-web/dist/chrome.js")).href);
  const chrome = await ChromeCdp.launch();
  try {
    await each(pages, 8, async (row) => {
      const [name] = row;
      const page = await chrome.page(Number(width), Number(height));
      const started = [];
      if (moment(row) !== undefined) {
        chrome.on("Animation.animationStarted", page.sessionId, (message) => started.push(message.animation));
        await chrome.send("Animation.enable", {}, page.sessionId);
      }
      await chrome.navigate(page, pathToFileURL(folder(`project/pages/${name}.html`)).href);
      // A script alone can set this state; dui records it in this attribute.
      await chrome.evaluate(page, `for (const box of document.querySelectorAll("[data-dui-control-indeterminate]")) box.indeterminate = true`, true);
      if (moment(row) !== undefined) await stopAt(chrome, page, started, moment(row));
      fs.writeFileSync(folder(`chrome/${name}.png`), await chrome.screenshot(page));
      await chrome.closePage(page);
    });
  } finally {
    await chrome.close();
  }
}

const build = spawnSync("npm", ["--prefix", "adapters/render-web", "run", "build"], { cwd: repoRoot, encoding: "utf8" });
if (build.status !== 0) throw new Error(build.stdout + build.stderr);
await Promise.all([drawPages(), drawInChrome()]);

const [limit, most] = [Number(option("--color", "24")), Number(option("--pixels", "8"))];
const rows = pages.map(([name]) => {
  try {
    const report = JSON.parse(fs.readFileSync(folder(`dui/${name}.png.json`), "utf8"));
    if (report.error) throw new Error(report.error);
    const reported = [...new Set((report.unrenderable ?? []).map((issue) => `${issue.property}: ${issue.reason}`))];
    const [ours, theirs] = ["dui", "chrome"].map((side) => readPng(folder(`${side}/${name}.png`)));
    const { pixels, text } = difference(ours, theirs, limit);
    return { name, pixels, text, reported, equal: pixels <= most };
  } catch (error) {
    return { name, pixels: -1, text: String(error.message ?? error), reported: [], equal: false };
  }
});
for (const row of rows.filter((row) => !row.equal)) {
  console.log(`${row.name}\t${row.text}\t(${row.reported.join("; ") || "not reported"})`);
}
if (option("--json")) fs.writeFileSync(option("--json"), `${JSON.stringify(rows)}\n`);
console.log(`${rows.filter((row) => row.equal).length} of ${rows.length} pages are equal to Chrome's`);
