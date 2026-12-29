#!/usr/bin/env node
// Compares what dui draws of pages in motion with Chrome at the same moments. Build `dui`
// and the drawing tool first (see the gpui-pictures Rust example), then:
//   node adapters/render-gpui/scripts/compare-chrome-motion.mjs [--filter a,b] [--color N]
//     [--pixels N] [--json FILE] [--out DIR] [--tool FILE] [--dui FILE]
//     [--cases FILE]
// Chrome opens each page of --cases (motion-cases.mjs) once and stops every animation at each
// time. dui maps the same page, and one `dui expand --at-time` gives the models of all its
// moments. A page counts as equal when every moment has at most --pixels (8) pixels more than --color
// (8) apart.

import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { adapterRoot, drawInDui, option, repoRoot, run, preferCachedChrome } from "./chrome-models.mjs";
import { difference } from "./picture-diff.mjs";
import { readPng } from "./png.mjs";

const file = path.resolve(option("--cases", path.join(adapterRoot, "scripts/motion-cases.mjs")));
const { CASES, page } = await import(pathToFileURL(file));
const SIZE = { width: 240, height: 160 };
const out = path.resolve(option("--out", path.join(adapterRoot, "target/chrome-motion")));
const dui = path.resolve(option("--dui", path.join(repoRoot, "target/debug/dui")));
const filters = option("--filter")?.split(",").filter(Boolean);
const cases = CASES.filter(({ name }) => !filters || filters.some((part) => name.includes(part)));
const moments = cases.flatMap((entry) => entry.times.map((time) => ({ entry, time, name: `${entry.name}@${time}` })));

/// Runs `work` on every item, `width` at a time.
async function pool(items, width, work) {
  const rest = [...items];
  await Promise.all(Array.from({ length: width }, async () => {
    while (rest.length) await work(rest.shift());
  }));
}

// The archive of dui lies in the home folder; these pages have one of their own.
const HOME = path.join(out, "home");

const answer = (args, cwd) => new Promise((resolve, reject) => {
  const child = spawn(dui, args, { cwd, env: { ...process.env, HOME }, stdio: ["ignore", "pipe", "pipe"] });
  let [stdout, stderr] = ["", ""];
  child.stdout.on("data", (text) => { stdout += text; });
  child.stderr.on("data", (text) => { stderr += text; });
  child.on("error", reject);
  child.on("close", (status) => status === 0
    ? resolve(JSON.parse(stdout))
    : reject(new Error(`dui ${args[0]}: ${stderr || stdout}`)));
});

/// A page whose box takes another class: the class becomes an input with a value in each of
/// two states. Returns the arguments that name the change.
function withStates(entry, source, project) {
  const model = JSON.parse(fs.readFileSync(source, "utf8"));
  const [component] = model.components;
  const boxes = [component.root];
  while (boxes[0].props?.class?.value !== "a") boxes.push(...boxes.shift().children ?? []);
  const [box] = boxes;
  const slot = `${component.id}/class`;
  box.props.class = { kind: "slot", slot };
  component.slots = [{ id: slot, name: "class", kind: "prop", type: { kind: "string" }, origin: "syntax", location: box.location }];
  fs.writeFileSync(source, JSON.stringify(model));
  const inputs = path.join(project, "inputs.json");
  const state = (value) => ({ slots: { [slot]: value } });
  fs.writeFileSync(inputs, JSON.stringify({ defaultState: "before", states: { before: state("a"), after: state(entry.becomes) } }));
  return ["--inputs", inputs, "--state", "after", "--from-state", "before"];
}

/// Where dui puts the model of a moment, next to the files it names.
const modelOf = ({ entry, time }) => path.join(out, "models", entry.name, `${time}.json`);

/// The models of the moments of one page, and what dui says is missing from them.
async function expandPage(entry, notes) {
  const project = path.join(out, "pages", entry.name);
  const map = await answer(["map", "--html-dir", "page"], project);
  const source = path.join(map.output, map.sourceModel);
  const [component] = JSON.parse(fs.readFileSync(source, "utf8")).components;
  const more = entry.becomes ? withStates(entry, source, project) : entry.script ? ["--execute"] : [];
  const expand = async (times, options) => {
    const [time] = times;
    const file = modelOf({ entry, time });
    const reply = await answer(["expand", source, "--component", component.id, "--width", SIZE.width, "--height", SIZE.height,
      "--out", times.length > 1 ? path.dirname(file) : file, "--omit-expansion-report", "--at-time", times, ...options].map(String), project);
    return reply.frames ?? [reply];
  };
  if (entry.progress !== undefined) {
    const [{ frame }] = await expand(entry.times.slice(0, 1), more);
    const scrolled = frame.open.filter(({ reason }) => reason.includes("scroll timeline"));
    more.push(...scrolled.flatMap(({ animation }) => ["--progress", `${animation}=${entry.progress}`]));
  }
  for (const { frame } of await expand(entry.times, more)) {
    const name = `${entry.name}@${frame.timeMs}`;
    notes.set(name, [...frame.open.map((note) => `${note.property ?? note.animation}: ${note.reason}`),
      ...frame.waiting.map((note) => `${note.animation}: waiting`)]);
  }
  fs.rmSync(map.output, { recursive: true, force: true });
}

async function drawMoments(notes) {
  const draw = (entry) => expandPage(entry, notes).catch((error) => {
    for (const time of entry.times) notes.set(`${entry.name}@${time}`, [error.message.trim()]);
  });
  await pool(cases, 6, draw);
  const list = path.join(out, "dui.tsv");
  fs.writeFileSync(list, moments.filter((moment) => fs.existsSync(modelOf(moment))).map((moment) =>
    [modelOf(moment), path.join(out, "dui", `${moment.name}.png`), SIZE.width, SIZE.height].join("\t")).join("\n"));
  await drawInDui(list);
}

/// Stops the page before its first frame and moves every animation, and the clock of every SVG's
/// SMIL animations, to one time. A new effect keeps the value it had without its animation until
/// its time changes, so it moves once more.
/// Along a scroll timeline the time of an animation counts from the start of its range.
const STOP = `window.stopped = document.getAnimations();
for (const animation of window.stopped) animation.pause();
// SMIL is not in getAnimations(): each outermost SVG holds the clock of its own animations.
window.clocks = [...document.querySelectorAll("svg")].filter((svg) => !svg.parentElement.closest("svg"));
for (const svg of window.clocks) svg.pauseAnimations();
const startOfRange = ({ rangeStart }) => Number.parseFloat(rangeStart?.offset ?? rangeStart) || 0;
window.moveTo = (time, progress) => {
  for (const animation of window.stopped) {
    animation.currentTime = animation.timeline instanceof ScrollTimeline
      ? CSS.percent(progress * 100 - startOfRange(animation))
      : time;
  }
  for (const svg of window.clocks) svg.setCurrentTime(time / 1000);
  document.documentElement.getBoundingClientRect();
};
window.moveTo(1, 0);
document.getAnimations().forEach((animation) => getComputedStyle(animation.effect.target).opacity);`;

/// The change of class, after the page had a style without it.
const turned = ({ becomes }) => becomes === undefined ? "" : `{
  const box = document.querySelector(".a");
  getComputedStyle(box).opacity;
  box.className = ${JSON.stringify(becomes)};
}`;

async function drawInChrome() {
  preferCachedChrome();
  await run("npm", ["--prefix", "adapters/render-web", "run", "build"]);
  const { ChromeCdp } = await import(pathToFileURL(path.join(repoRoot, "adapters/render-web/dist/chrome.js")));
  const cdp = await ChromeCdp.launch();
  try {
    await pool(cases, 6, async (entry) => {
      const file = path.join(out, "pages", entry.name, "chrome.html");
      fs.writeFileSync(file, page(entry).replace("</body>", `<script>${turned(entry)}${STOP}</script></body>`));
      const tab = await cdp.page(SIZE.width, SIZE.height, "light");
      await cdp.navigate(tab, pathToFileURL(file).href);
      for (const time of entry.times) {
        await cdp.evaluate(tab, `window.moveTo(${time}, ${entry.progress ?? 0})`);
        fs.writeFileSync(path.join(out, "chrome", `${entry.name}@${time}.png`), await cdp.screenshot(tab));
      }
      await cdp.closePage(tab);
    });
  } finally {
    await cdp.close();
  }
}

/// What the painter says it does not draw as Chrome does.
function painterNotes(name) {
  const file = path.join(out, "dui", `${name}.png.json`);
  if (!fs.existsSync(file)) return [];
  const { unrenderable = [] } = JSON.parse(fs.readFileSync(file, "utf8"));
  return unrenderable.map(({ property, reason }) => `${property}: ${reason}`);
}

function compare(name, limit) {
  try {
    const [ours, theirs] = ["dui", "chrome"].map((side) => readPng(path.join(out, side, `${name}.png`)));
    return difference(ours, theirs, limit);
  } catch (error) {
    return { pixels: -1, text: String(error.message ?? error) };
  }
}

fs.rmSync(out, { recursive: true, force: true });
for (const dir of ["home", "models", "dui", "chrome"]) fs.mkdirSync(path.join(out, dir), { recursive: true });
for (const entry of cases) {
  fs.mkdirSync(path.join(out, "pages", entry.name, "page"), { recursive: true });
  fs.writeFileSync(path.join(out, "pages", entry.name, "page/index.html"), page(entry));
}
const notes = new Map();
const started = Date.now();
await Promise.all([drawMoments(notes), drawInChrome()]);
const [limit, most] = [Number(option("--color", "8")), Number(option("--pixels", "8"))];
const rows = moments.map(({ name, entry, time }) => {
  const { pixels, text } = compare(name, limit);
  return { page: entry.name, time, pixels, text, open: [...(notes.get(name) ?? []), ...painterNotes(name)], equal: pixels >= 0 && pixels <= most };
});
for (const row of rows.filter((row) => !row.equal || row.open.length)) {
  console.log([`${row.page}@${row.time}`, row.equal ? "equal" : row.text, ...row.open].join("\t"));
}
if (option("--json")) fs.writeFileSync(option("--json"), `${JSON.stringify(rows)}\n`);
const pages = cases.filter((entry) => rows.every((row) => row.page !== entry.name || row.equal)).length;
console.log(`${rows.filter((row) => row.equal).length} of ${rows.length} moments and ${pages} of ${cases.length} pages are equal to Chrome's (${Math.round((Date.now() - started) / 1000)} s, ${os.availableParallelism()} cores)`);
