// What the picture comparisons share: their options, the drawing tool and the Chrome they start.

import { execFileSync, spawn } from "node:child_process";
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
