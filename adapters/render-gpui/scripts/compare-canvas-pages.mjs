#!/usr/bin/env node
// Compares, end to end, what dui paints of a page whose script draws on a canvas with what
// Chrome paints of the same page. Each page in fixtures/canvas-pages is a script that draws
// with `ctx` on a 300x150 canvas at the top left of a 390x844 page. dui runs it in the
// browserless runtime (`dui expand --execute`), turns the recorded frame into the model's
// drawing, and the GPUI painter draws the expanded model; Chrome runs the same script.
// Build dui and the drawing tool first:
//   cargo build -p dui
//   cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \
//     --target-dir adapters/render-gpui/target
//   node adapters/render-gpui/scripts/compare-canvas-pages.mjs [--filter a,b] [--color N]
//     [--pixels N] [--json FILE] [--out DIR] [--dui FILE] [--tool FILE]
// Pixels are counted as in compare-chrome-pictures.mjs. The pictures stay in --out
// (target/canvas-pages), one folder per page.

import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { adapterRoot, chromePath, option, repoRoot, run } from "./chrome-models.mjs";
import { differingPixels } from "./picture-difference.mjs";
import { readPng } from "./png.mjs";

const pages = path.join(adapterRoot, "fixtures/canvas-pages");
const out = path.resolve(option("--out", path.join(adapterRoot, "target/canvas-pages")));
const [width, height] = [390, 844];
const COMPONENT = "src/routes/login.tsx#LoginCard";

/// The script every page starts with: the component's root and the canvas it draws on.
const HEADER = `const main = document.createElement('main');
main.setAttribute('data-dui-component', '${COMPONENT}');
main.style.margin = '0'; main.style.padding = '0';
document.getElementById('root').appendChild(main);
const canvas = document.createElement('canvas');
canvas.width = 300; canvas.height = 150; canvas.style.display = 'block';
main.appendChild(canvas);
const ctx = canvas.getContext('2d');
`;

const page = (body) =>
  `<!doctype html><html><head><title>canvas</title><style>html,body{margin:0}</style></head><body><div id="root"></div>${body}</body></html>`;

/// Writes the built project of one page and expands its component with execution.
function expand(name, script, dir) {
  const dist = path.join(dir, "project/dist");
  fs.mkdirSync(path.join(dist, "assets"), { recursive: true });
  fs.mkdirSync(path.join(dir, "model"), { recursive: true });
  fs.writeFileSync(path.join(dist, "assets/index.js"), script);
  fs.writeFileSync(path.join(dist, "index.html"), page('<script type="module" src="/assets/index.js"></script>'));
  const model = path.join(dir, "model/source-model.json");
  fs.copyFileSync(path.join(repoRoot, "crates/dui-expand/tests/fixtures/obora-shaped-model.json"), model);
  fs.writeFileSync(path.join(dir, "model/snapshot.json"), JSON.stringify({ projectRoot: path.join(dir, "project") }));
  const environment = { language: "en-US", resources: {}, scrollbar: { type: "overlay" } };
  const inputs = { version: 1, defaultState: "default", states: { default: { slots: {}, expressions: {}, environment, execution: { url: "/demo" } } } };
  fs.writeFileSync(path.join(dir, "inputs.json"), JSON.stringify(inputs));
  const expanded = path.join(dir, "expanded.json");
  const dui = path.resolve(option("--dui", path.join(repoRoot, "target/debug/dui")));
  const result = spawnSync(dui, ["expand", model, "--component", COMPONENT, "--inputs", path.join(dir, "inputs.json"),
    "--width", String(width), "--height", String(height), "--out", expanded, "--execute"], { encoding: "utf8" });
  if (result.status !== 0) throw new Error(`${name}: dui expand failed: ${result.stderr}`);
  return expanded;
}

/// The canvas reasons the expanded model carries: why a frame was not recorded or not drawn.
function canvasReasons(value, found = []) {
  if (Array.isArray(value)) value.forEach((item) => canvasReasons(item, found));
  else if (value && typeof value === "object") {
    const reason = value.props?.["data-dui-canvas-reason"]?.value;
    if (reason) found.push(reason);
    Object.values(value).forEach((item) => canvasReasons(item, found));
  }
  return found;
}

const filters = option("--filter")?.split(",").filter(Boolean);
const names = fs.readdirSync(pages).filter((name) => name.endsWith(".js"))
  .map((name) => name.replace(/\.js$/, "")).filter((name) => !filters || filters.some((part) => name.includes(part))).sort();
fs.rmSync(out, { recursive: true, force: true });
const chrome = chromePath();
if (!chrome) throw new Error("no Chrome: set DUI_CHROME");
const jobs = [];
const reasons = {};
for (const name of names) {
  const dir = path.join(out, name);
  const script = HEADER + fs.readFileSync(path.join(pages, `${name}.js`), "utf8");
  const expanded = expand(name, script, dir);
  reasons[name] = canvasReasons(JSON.parse(fs.readFileSync(expanded, "utf8")));
  jobs.push([expanded, path.join(dir, "dui.png"), width, height].join("\t"));
  fs.writeFileSync(path.join(dir, "reference.html"), page(`<script>${script}</script>`));
  const shot = spawnSync(chrome, ["--headless", "--hide-scrollbars", "--force-device-scale-factor=1",
    `--window-size=${width},${height}`, `--screenshot=${path.join(dir, "chrome.png")}`, `file://${path.join(dir, "reference.html")}`]);
  if (shot.status !== 0) throw new Error(`${name}: Chrome exited with ${shot.status}`);
}
fs.writeFileSync(path.join(out, "dui.tsv"), jobs.join("\n"));
await run(path.resolve(option("--tool", path.join(adapterRoot, "target/debug/draw-models"))), [path.join(out, "dui.tsv")]);
const limit = Number(option("--color", "24"));
const most = Number(option("--pixels", "8"));
const rows = names.map((name) => {
  const dir = path.join(out, name);
  const report = JSON.parse(fs.readFileSync(path.join(dir, "dui.png.json"), "utf8"));
  const reported = [...reasons[name], ...(report.unrenderable ?? [])
    .filter((issue) => /draw|canvas/i.test(issue.property)).map((issue) => `${issue.property}: ${issue.reason}`)];
  const { pixels, left, top, right, bottom } = differingPixels(
    readPng(path.join(dir, "dui.png")), readPng(path.join(dir, "chrome.png")), limit);
  const text = pixels ? `${pixels} pixels in ${right - left + 1}x${bottom - top + 1} at ${left},${top}` : "";
  return { name, pixels, text, reported, equal: pixels <= most };
});
for (const row of rows) {
  const note = row.reported.length ? `\t(reported: ${row.reported.join("; ")})` : "";
  if (!row.equal || note) console.log(`${row.name}\t${row.text}${note}`);
}
if (option("--json")) fs.writeFileSync(option("--json"), `${JSON.stringify(rows)}\n`);
console.log(`${rows.filter((row) => row.equal).length} of ${rows.length} canvas pages are equal to Chrome's`);
