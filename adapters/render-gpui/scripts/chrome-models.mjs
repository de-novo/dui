// Models drawn by both dui and Chrome for a comparison: which ones, how they are prepared,
// and the Chrome that draws them.

import { execFileSync, spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

export const adapterRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
export const repoRoot = path.resolve(adapterRoot, "../..");
export const option = (name, fallback) => {
  const index = process.argv.indexOf(name);
  return index < 0 ? fallback : process.argv[index + 1];
};

/// The folders whose models are compared by default: the generated cells, and the models of
/// properties that have no generated cell.
const MODEL_DIRS = ["cells", "cell-sets", "pictures"].map((name) =>
  path.join(repoRoot, "adapters/render-web/fixtures", name));

/// The models of one folder as `[file name, model]`. A cell set file (`fixtures/cell-sets`)
/// holds many cells, and a picture set file (`fixtures/pictures`) many pictures; each is
/// named as the file of its own would be.
function modelsIn(dir) {
  const models = [];
  const entries = [];
  for (const name of fs.readdirSync(dir).sort()) {
    if (!name.endsWith(".json") || name.endsWith(".assert.json") || name === "manifest.json") continue;
    const json = JSON.parse(fs.readFileSync(path.join(dir, name), "utf8"));
    if (path.basename(dir) === "cell-sets") {
      for (const [cell, { model }] of Object.entries(json.cells))
        models.push([`${cell.replaceAll("=", "--").replaceAll(":", "@")}.json`, model]);
    } else if (path.basename(dir) === "pictures") {
      for (const [picture, model] of Object.entries(json.models)) entries.push([`${picture}.json`, model]);
    } else models.push([name, json]);
  }
  // Pictures come in the order of their names, as their files of their own did.
  entries.sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0));
  return [...models, ...entries];
}

/// Writes the images a model carries as `data:` URLs next to it, as extraction does, so that
/// both sides read the same file.
function writeImages(value, dir) {
  if (Array.isArray(value)) return value.forEach((item) => writeImages(item, dir));
  if (!value || typeof value !== "object") return;
  const image = value.props?.assetSrc;
  const data = typeof image?.value === "string" && image.value.match(/^data:image\/(svg|png|jpeg)[^,]*?(;base64)?,(.*)$/s);
  if (data) {
    const bytes = data[2] ? Buffer.from(data[3], "base64") : Buffer.from(decodeURIComponent(data[3]));
    const name = `asset-${createHash("sha256").update(bytes).digest("hex").slice(0, 16)}.${data[1]}`;
    fs.writeFileSync(path.join(dir, name), bytes);
    image.value = name;
  }
  for (const item of Object.values(value)) writeImages(item, dir);
}

/// The test fonts of the cells by their sha-256 (`adapters/render-web/fixtures/cell-fonts`).
let cellFonts;

/// Copies the cell fonts a model's faces name into `dir` under their asset names, as the web
/// check does, so that both sides draw with the face.
function stageCellFonts(model, dir) {
  const sources = (model.documentStyle?.fontFaces ?? []).flatMap((face) =>
    (face.sources ?? []).filter((source) => source?.kind === "asset"));
  if (!sources.length) return;
  if (!cellFonts) {
    const fonts = path.join(repoRoot, "adapters/render-web/fixtures/cell-fonts");
    cellFonts = new Map(fs.readdirSync(fonts).filter((name) => name.endsWith(".ttf")).map((name) => {
      const bytes = fs.readFileSync(path.join(fonts, name));
      return [createHash("sha256").update(bytes).digest("hex"), bytes];
    }));
  }
  for (const source of sources) {
    const bytes = cellFonts.get(String(source.sha256));
    const target = path.join(dir, String(source.asset));
    if (bytes && !fs.existsSync(target)) fs.writeFileSync(target, bytes);
  }
}

/// The folder each prepared model comes from (`cells`, `cell-sets` or `pictures`), by name.
export const modelOrigins = new Map();

/// Copies the chosen models to `out/models` as complete documents. A root element without a
/// font gets one that both sides have, because their default fonts differ. The root element
/// of the model is the root of the page, so its font size is what `rem` reads (CSS Values 4
/// §6.1.2); the web renderer does the same for `rlh`. A model whose name another folder already
/// has takes its folder's name along, so that both are compared.
export function prepareModels(out) {
  const dirs = option("--dir")?.split(",").map((dir) => path.resolve(dir)) ?? MODEL_DIRS.filter((dir) => fs.existsSync(dir));
  const filters = option("--filter")?.split(",").filter(Boolean);
  const lineHeight = option("--line-height");
  const prepared = path.join(out, "models");
  fs.rmSync(prepared, { recursive: true, force: true });
  fs.mkdirSync(prepared, { recursive: true });
  const names = new Set();
  for (const dir of dirs) {
    for (const name of fs.readdirSync(dir)) {
      if (name.startsWith("asset-")) fs.copyFileSync(path.join(dir, name), path.join(prepared, name));
    }
    for (const [name, model] of modelsIn(dir)) {
      if (filters && !filters.some((part) => name.includes(part))) continue;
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
      const size = model.components?.[0]?.root?.style
        ?.findLast((entry) => entry.property === "fontSize" && !entry.when)?.value;
      const document = (model.documentStyle ??= {});
      document.rootFontSize ??= { value: size?.kind === "length" && size.unit === "px" ? size.value : 16, unit: "px" };
      document.colorScheme ??= "light";
      writeImages(model, prepared);
      stageCellFonts(model, prepared);
      const own = names.has(name) ? `${path.basename(name, ".json")}@${path.basename(dir)}.json` : name;
      fs.writeFileSync(path.join(prepared, own), JSON.stringify(model));
      names.add(own);
      modelOrigins.set(own, path.basename(dir));
    }
  }
  return [...names];
}

/// Writes the job list of one side: model, output file, width and height of each line.
export function jobList(out, side, names, suffix = "") {
  fs.mkdirSync(path.join(out, side), { recursive: true });
  const file = path.join(out, `${side}.tsv`);
  const size = [option("--width", "390"), option("--height", "844")];
  fs.writeFileSync(file, names.map((name) =>
    [path.join(out, "models", name), path.join(out, side, `${name}${suffix}`), ...size].join("\t")).join("\n"));
  return file;
}

export const run = (command, args, options = {}) => new Promise((resolve, reject) => {
  const child = spawn(command, args, { cwd: repoRoot, stdio: ["ignore", "ignore", "inherit"], ...options });
  child.on("error", reject);
  child.on("close", (status) => status === 0 ? resolve() : reject(new Error(`${command} exited with ${status}`)));
});

/// The picture tool under a name of its own, for which macOS does not smooth fonts. The system
/// reads that setting (`AppleFontSmoothing`) from what is stored for the program's name, so
/// neither the user's own setting nor another run of the tool changes.
function withPlainGlyphs(tool) {
  if (process.platform !== "darwin") return tool;
  const plain = `${tool}-plain`;
  if (fs.statSync(plain, { throwIfNoEntry: false })?.ino !== fs.statSync(tool).ino) {
    fs.rmSync(plain, { force: true });
    fs.linkSync(tool, plain);
  }
  execFileSync("defaults", ["write", path.basename(plain), "AppleFontSmoothing", "-int", "0"]);
  return plain;
}

/// Draws a job list with the picture tool. The tool draws one picture after another, so the
/// list is dealt out to a few of them side by side. With `plainGlyphs` macOS does not thicken
/// the strokes of the glyphs, for pictures compared with those of another system.
export async function drawInDui(list, { plainGlyphs = false } = {}) {
  const given = path.resolve(option("--tool", path.join(adapterRoot, "target/debug/draw-models")));
  const tool = plainGlyphs ? withPlainGlyphs(given) : given;
  const jobs = fs.readFileSync(list, "utf8").split("\n").filter(Boolean);
  const count = Math.max(1, Math.min(4, os.availableParallelism() - 2, jobs.length));
  await Promise.all(Array.from({ length: count }, (_, index) => {
    const share = `${list}.${index}`;
    fs.writeFileSync(share, jobs.filter((_, at) => at % count === index).join("\n"));
    return run(tool, [share]);
  }));
}

/// Playwright's own Chrome, when the machine has no other.
export function preferCachedChrome() {
  if (process.env.DUI_CHROME) return;
  const cache = path.join(os.homedir(), "Library/Caches/ms-playwright");
  const shell = fs.existsSync(cache)
    ? fs.globSync("chromium_headless_shell-*/chrome*/chrome-headless-shell", { cwd: cache }).sort().at(-1)
    : undefined;
  if (shell) process.env.DUI_CHROME = path.join(cache, shell);
}

/// Builds the web renderer and draws `list` with it in Chrome.
export async function drawInChrome(list, ...flags) {
  preferCachedChrome();
  const build = spawnSync("npm", ["--prefix", "adapters/render-web", "run", "build"], { cwd: repoRoot, encoding: "utf8" });
  if (build.status !== 0) throw new Error(build.stdout + build.stderr);
  await run(process.execPath, [path.join(repoRoot, "adapters/render-web/dist/model-boxes.js"), list, ...flags]);
}
