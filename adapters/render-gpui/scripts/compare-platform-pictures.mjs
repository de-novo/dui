#!/usr/bin/env node
// Compares the pictures dui paints of platform controls with the pictures that the platform's
// own toolkit draws of the same controls in a reference host. Build the tools and run the host
// first:
//   cargo build --example expand_controls -p dui-core
//   cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \
//     --target-dir adapters/render-gpui/target
//   node scripts/platforms/appkit-controls.mjs
//   node adapters/render-gpui/scripts/compare-platform-pictures.mjs [--filter a,b]
//     [--color N] [--pixels N] [--near N] [--json FILE] [--out DIR]
// The metric is the one of compare-chrome-pictures.mjs: a pixel differs when its color is more
// than N (24) outside the range of the pixels next to it in the other picture. Pixels inside
// the rect where the toolkit puts the title count apart, as text: the two sides rasterize
// glyphs with their own antialiasing. A case is equal with at most --pixels (8) other pixels,
// near with at most --near percent (2) of the control's area, and different otherwise.

import fs from "node:fs";
import path from "node:path";
import { adapterRoot, option, repoRoot, run } from "./chrome-models.mjs";
import { marks } from "./picture-diff.mjs";
import { readPng } from "./png.mjs";

const HOSTS = {
  appkit: {
    measured: "rules/controls/measured/appkit.v1.json",
    pictures: "target/appkit-host/pictures",
    margin: 8,
    windowColor: "windowBackgroundColor",
  },
};
const SCENES = ["light", "dark", "light-inactive", "dark-inactive"];
/// Where each recorded text of the host goes in the control, by kind.
const SLOTS = {
  title: { "group-box": "title", default: "label" },
  string: { "text-label": "content", default: "text" },
  placeholder: { default: "placeholder" },
  content: { default: "content" },
};

const look = option("--host", "appkit");
const host = HOSTS[look];
const out = path.resolve(option("--out", path.join(adapterRoot, "target/platform-pictures", look)));
const read = (file) => JSON.parse(fs.readFileSync(path.join(repoRoot, file), "utf8"));
const measured = read(host.measured);
const drawn = new Set(Object.keys(read(`rules/controls/${look}.v1.json`).controls));
const sizeName = (size) => size?.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
const location = { file: "host", line: 1, column: 1, start: 0, end: 1 };
const declare = (property, value) => ({ property, value, from: { syntax: "inline", text: "host", location } });
const px = (value) => ({ kind: "length", value, unit: "px" });

/// A model of one case in one scene: the window background with the control at the margin.
function model(id, one, scene, width, height) {
  const dark = scene.startsWith("dark");
  const state = [...one.states, ...(scene.endsWith("inactive") ? ["inactive"] : [])];
  const control = { kind: one.kind, look, scheme: dark ? "dark" : "light" };
  if (one.variant) control.variant = one.variant;
  if (one.size) control.size = sizeName(one.size);
  if (state.length) control.state = state;
  if (one.numbers) control.numbers = one.numbers;
  const children = [];
  const slots = {};
  for (const [name, value] of Object.entries(one.texts ?? {})) {
    const slot = SLOTS[name]?.[one.kind] ?? SLOTS[name]?.default;
    if (!slot) continue;
    for (const text of [value].flat()) {
      const child = `${slot}.${children.length}`;
      children.push({ kind: "text", id: child, location, parts: [{ kind: "literal", value: text }] });
      if (slot !== "content") (slots[slot] ??= []).push(child);
    }
  }
  if (Object.keys(slots).length) control.slots = slots;
  const element = { kind: "element", id: "control", tag: "Control", location, control };
  if (children.length) element.children = children;
  const background = measured.colors[host.windowColor][dark ? "dark" : "light"];
  const root = {
    kind: "element",
    id: "root",
    tag: "div",
    location,
    style: [
      declare("width", px(width)),
      declare("height", px(height)),
      declare("background", { kind: "color", value: background }),
      declare("direction", { kind: "keyword", value: "column" }),
      declare("alignItems", { kind: "keyword", value: "start" }),
      ...["paddingTop", "paddingEnd", "paddingBottom", "paddingStart"].map((side) => declare(side, px(host.margin))),
    ],
    children: [element],
  };
  return {
    schemaVersion: 1,
    extractor: { name: "compare-platform-pictures", version: "1" },
    files: [{ path: "host", language: "swift", sha256: "0".repeat(64) }],
    components: [{ id: `host#${id}`, name: id, location, root }],
    documentStyle: { rootFontSize: { value: 13, unit: "px" }, colorScheme: dark ? "dark" : "light" },
  };
}

/// The rect where the toolkit draws the title, one pixel wider on each side.
function textRect(one) {
  const title = one.cell?.titleRect;
  if (!title || !one.texts) return;
  const inset = one.geometry?.alignmentRectInsets ?? {};
  const left = Math.floor(host.margin + title.x - (inset.left ?? 0)) - 1;
  const top = Math.floor(host.margin + title.y - (inset.top ?? 0)) - 1;
  return { left, top, right: Math.ceil(left + title.width) + 2, bottom: Math.ceil(top + title.height) + 2 };
}

function compare(job, limit) {
  const report = JSON.parse(fs.readFileSync(`${job.dui}.json`, "utf8"));
  if (report.error) return { pixels: -1, text: 0, error: report.error };
  const dui = readPng(job.dui);
  const platform = readPng(job.host);
  const mark = marks(dui, platform, limit);
  const rect = textRect(job.case);
  let [pixels, text] = [0, 0];
  mark.forEach((set, at) => {
    if (!set) return;
    const [x, y] = [at % dui.width, Math.floor(at / dui.width)];
    if (rect && x >= rect.left && x < rect.right && y >= rect.top && y < rect.bottom) text += 1;
    else pixels += 1;
  });
  return { pixels, text, unrenderable: (report.unrenderable ?? []).map((issue) => issue.property) };
}

const filters = option("--filter")?.split(",").filter(Boolean);
const jobs = [];
fs.rmSync(out, { recursive: true, force: true });
for (const dir of ["models", "expanded", "dui"]) fs.mkdirSync(path.join(out, dir), { recursive: true });
for (const [id, one] of Object.entries(measured.cases)) {
  if (!drawn.has(one.kind) || (filters && !filters.some((part) => id.includes(part)))) continue;
  for (const scene of SCENES) {
    const picture = path.join(repoRoot, host.pictures, `${id}-${scene}@1x.png`);
    if (!fs.existsSync(picture)) continue;
    const { width, height } = readPng(picture);
    const name = `${id}-${scene}`;
    const file = path.join(out, "models", `${name}.json`);
    fs.writeFileSync(file, JSON.stringify(model(id, one, scene, width, height)));
    jobs.push({ id, scene, case: one, name, width, height, model: file, host: picture,
      expanded: path.join(out, "expanded", `${name}.json`), dui: path.join(out, "dui", `${name}.png`) });
  }
}
if (!jobs.length) throw new Error(`no pictures of the ${look} host; run its script first`);
await run(path.join(repoRoot, "target/debug/examples/expand_controls"), jobs.flatMap((job) => [job.model, job.expanded]));
const list = path.join(out, "dui.tsv");
fs.writeFileSync(list, jobs.map((job) => [job.expanded, job.dui, job.width, job.height].join("\t")).join("\n"));
await run(path.resolve(option("--tool", path.join(adapterRoot, "target/debug/draw-models"))), [list]);

const limit = Number(option("--color", "24"));
const most = Number(option("--pixels", "8"));
const near = Number(option("--near", "2")) / 100;
const rows = jobs.map((job) => {
  const open = JSON.parse(fs.readFileSync(job.expanded, "utf8")).components[0].root.children[0].control.open ?? [];
  const found = compare(job, limit);
  const frame = job.case.geometry.frame;
  const verdict = found.pixels < 0 ? "error" : found.pixels <= most ? "equal" : found.pixels <= near * frame.width * frame.height ? "near" : "different";
  return { id: job.id, scene: job.scene, kind: job.case.kind, verdict, ...found, open, captureLimit: job.case.captureLimit };
});
const kinds = {};
for (const row of rows) {
  const entry = (kinds[row.kind] ??= { equal: 0, near: 0, different: 0, error: 0, text: 0 });
  entry[row.verdict] += 1;
  entry.text += row.text > 0 ? 1 : 0;
}
for (const [kind, count] of Object.entries(kinds).sort(([a], [b]) => a.localeCompare(b)))
  console.log(`${kind}: ${count.equal} equal, ${count.near} near, ${count.different} different${count.error ? `, ${count.error} errors` : ""}; text differs in ${count.text}`);
const total = rows.reduce((sum, row) => ({ ...sum, [row.verdict]: (sum[row.verdict] ?? 0) + 1 }), {});
console.log(`${rows.length} pictures: ${JSON.stringify(total)}`);
const json = option("--json");
if (json) fs.writeFileSync(json, JSON.stringify(rows, null, 1));
