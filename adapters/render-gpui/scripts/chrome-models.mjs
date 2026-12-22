// Models drawn by both dui and Chrome for a comparison: which ones, how they are prepared,
// and the Chrome that draws them.

import { spawn, spawnSync } from "node:child_process";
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

/// Copies the chosen models to `out/models`. A root element without a font gets one that
/// both sides have, because their default fonts differ.
export function prepareModels(out) {
  const dir = path.resolve(option("--dir", path.join(repoRoot, "adapters/render-web/fixtures/cells")));
  const filters = option("--filter")?.split(",").filter(Boolean);
  const lineHeight = option("--line-height");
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
  return names;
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

export const run = (command, args) => new Promise((resolve, reject) => {
  const child = spawn(command, args, { cwd: repoRoot, stdio: ["ignore", "ignore", "inherit"] });
  child.on("error", reject);
  child.on("close", (status) => status === 0 ? resolve() : reject(new Error(`${command} exited with ${status}`)));
});

/// Builds the web renderer and draws `list` with it in Chrome.
export async function drawInChrome(list, ...flags) {
  // Playwright's own Chrome, when the machine has no other.
  if (!process.env.DUI_CHROME) {
    const cache = path.join(os.homedir(), "Library/Caches/ms-playwright");
    const shell = fs.existsSync(cache)
      ? fs.globSync("chromium_headless_shell-*/chrome*/chrome-headless-shell", { cwd: cache }).sort().at(-1)
      : undefined;
    if (shell) process.env.DUI_CHROME = path.join(cache, shell);
  }
  const build = spawnSync("npm", ["--prefix", "adapters/render-web", "run", "build"], { cwd: repoRoot, encoding: "utf8" });
  if (build.status !== 0) throw new Error(build.stdout + build.stderr);
  await run(process.execPath, [path.join(repoRoot, "adapters/render-web/dist/model-boxes.js"), list, ...flags]);
}
