#!/usr/bin/env node
// Compares the boxes dui-layout gives a model with the boxes Chrome gives the same model
// through the web renderer. Usage:
//   node adapters/render-gpui/scripts/compare-chrome-boxes.mjs [--filter a,b] [--dir DIR]
//     [--width W --height H] [--tolerance PX] [--line-height PX]
// DIR holds model files; the default is the web renderer's cell fixtures. A root element
// without a font gets one that both sides have, because their default fonts differ.
// --line-height gives root elements without one a fixed line height, which hides
// differences in font metrics.

import { spawnSync, spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const adapterRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const repoRoot = path.resolve(adapterRoot, "../..");
const option = (name, fallback) => {
  const index = process.argv.indexOf(name);
  return index < 0 ? fallback : process.argv[index + 1];
};
const dir = path.resolve(option("--dir", path.join(repoRoot, "adapters/render-web/fixtures/cells")));
const filters = option("--filter")?.split(",").filter(Boolean);
const width = option("--width", "390");
const height = option("--height", "844");
const tolerance = Number(option("--tolerance", "0.51"));
const lineHeight = option("--line-height");
const out = path.join(adapterRoot, "target/chrome-boxes");
const names = fs.readdirSync(dir)
  .filter((name) => name.endsWith(".json") && !name.endsWith(".assert.json") && name !== "manifest.json")
  .filter((name) => !filters || filters.some((part) => name.includes(part)));

const prepared = path.join(out, "models");
fs.rmSync(prepared, { recursive: true, force: true });
fs.mkdirSync(prepared, { recursive: true });
for (const name of names) {
  const model = JSON.parse(fs.readFileSync(path.join(dir, name), "utf8"));
  for (const { root } of model.components ?? []) {
    if (!root?.style) continue;
    const from = { syntax: "inline", text: "comparison default", location: root.location };
    const missing = (property, value) => {
      if (root.style.some((entry) => entry.property === property)) return;
      root.style.unshift({ property, value, from });
    };
    missing("fontFamily", { kind: "keyword", value: "Arial" });
    if (lineHeight) missing("lineHeight", { kind: "length", value: Number(lineHeight), unit: "px" });
  }
  fs.writeFileSync(path.join(prepared, name), JSON.stringify(model));
}

const list = (side) => {
  fs.mkdirSync(path.join(out, side), { recursive: true });
  const file = path.join(out, `${side}.tsv`);
  fs.writeFileSync(file, names.map((name) =>
    [path.join(prepared, name), path.join(out, side, name), width, height].join("\t")).join("\n"));
  return file;
};
// Playwright's own Chrome, when the machine has no other.
if (!process.env.DUI_CHROME) {
  const cache = path.join(os.homedir(), "Library/Caches/ms-playwright");
  const shell = fs.existsSync(cache)
    ? fs.globSync("chromium_headless_shell-*/chrome*/chrome-headless-shell", { cwd: cache }).sort().at(-1)
    : undefined;
  if (shell) process.env.DUI_CHROME = path.join(cache, shell);
}
const run = (command, args) => new Promise((resolve, reject) => {
  const child = spawn(command, args, { cwd: repoRoot, stdio: ["ignore", "ignore", "inherit"] });
  child.on("close", (status) => status === 0 ? resolve() : reject(new Error(`${command} exited with ${status}`)));
});
const build = spawnSync("npm", ["--prefix", "adapters/render-web", "run", "build"], { cwd: repoRoot, encoding: "utf8" });
if (build.status !== 0) throw new Error(build.stdout + build.stderr);
await Promise.all([
  run(path.join(adapterRoot, "target/debug/layout-boxes"), [list("dui")]),
  run(process.execPath, [path.join(repoRoot, "adapters/render-web/dist/model-boxes.js"), list("chrome")]),
]);

const read = (side, name) => JSON.parse(fs.readFileSync(path.join(out, side, name), "utf8"));
const rows = [];
let equal = 0;
for (const name of names) {
  const dui = read("dui", name);
  const chrome = read("chrome", name);
  if (dui.error || chrome.error) {
    rows.push({ name, worst: Infinity, text: dui.error ? `dui: ${dui.error}` : `chrome: ${chrome.error}` });
    continue;
  }
  const boxes = new Map(dui.map((box) => [box.id, box]));
  let worst = 0;
  let text = "";
  for (const box of chrome) {
    // A box without a layout box of its own has no geometry to compare.
    if (box.display === "contents" || box.display === "none" || box.placeholder) continue;
    const other = boxes.get(box.id);
    if (!other) {
      if (worst === 0) text = `${box.id}: missing in dui`;
      worst = Math.max(worst, 1);
      continue;
    }
    for (const side of ["x", "y", "width", "height"]) {
      const difference = Math.abs(box[side] - other[side]);
      if (difference > tolerance && difference > worst) {
        worst = difference;
        text = `${box.id}.${side}: chrome ${Math.round(box[side] * 100) / 100}, dui ${Math.round(other[side] * 100) / 100}`;
      }
    }
  }
  if (worst === 0) equal += 1;
  else rows.push({ name, worst, text });
}
rows.sort((a, b) => a.name.localeCompare(b.name));
for (const row of rows) console.log(`${row.name.replace(/\.json$/, "")}\t${row.text}`);
console.log(`${equal} of ${names.length} models have the same boxes as Chrome`);
