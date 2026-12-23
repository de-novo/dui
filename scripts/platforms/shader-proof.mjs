// Compares the pictures of shader-run.mjs with those an app draws with the same shaders, and
// writes both to fixtures/native-shaders with --write. It needs a Mac with Xcode, and shows no
// window.
//
//   node scripts/platforms/shader-proof.mjs [--write]
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { canvasPrograms, openShaderHost, runShaders } from "./shader-run.mjs";

const path = (name) => fileURLToPath(new URL(`../../${name}`, import.meta.url));
const source = path("scripts/platforms/shader-proof.metal");

const duotone = {
  effect: "color",
  function: "duotone",
  arguments: [
    { kind: "color", color: "#1a004dff" },
    { kind: "color", color: "#ffe699ff" },
  ],
};
const wave = {
  effect: "distortion",
  function: "wave",
  arguments: [
    { kind: "float", values: [0.25] },
    { kind: "float", values: [6, 14] },
  ],
  maxSampleOffset: [6, 0],
};
const split = {
  effect: "layer",
  function: "split",
  arguments: [{ kind: "float", values: [3] }, { kind: "boundingRect" }],
  maxSampleOffset: [3, 0],
};
const checks = { effect: "paint", function: "checks", arguments: [{ kind: "float", values: [7] }] };
const slope = { effect: "paint", function: "slope", arguments: [{ kind: "boundingRect" }], dithersColor: true };

const folder = realpathSync(mkdtempSync(join(tmpdir(), "shader-proof-")));
const stamp = {
  effect: "paint",
  function: "stamp",
  arguments: [{ kind: "boundingRect" }, { kind: "image", path: join(folder, "item-1.png") }],
};
const CASES = {
  color: [duotone],
  grouped: [duotone],
  distortion: [wave],
  layer: [split],
  chain: [duotone, wave],
  paint: [checks],
  image: [stamp],
  dithered: [slope],
  "canvas-color": [duotone],
  "canvas-color-layer": [duotone],
  "canvas-distortion": [wave],
  "canvas-layer": canvasPrograms([split]),
  "canvas-paint": canvasPrograms([stamp], [20, 10, 42, 20]),
};
/** The cases whose content SwiftUI composites before the shader. */
const TOGETHER = ["grouped", "canvas-color-layer"];
const host = openShaderHost();
try {
  const [library, binary] = [join(folder, "proof.metallib"), join(folder, "proof")];
  execFileSync("xcrun", ["metal", "-o", library, source]);
  execFileSync("xcrun", ["swiftc", "-parse-as-library", path("scripts/platforms/shader-proof.swift"), "-o", binary]);
  execFileSync(binary, [library, folder]);
  const items = [0, 1, 2].map((item) => join(folder, `item-${item}.png`));
  const out = { width: 84, height: 40, cases: {} };
  const files = {};
  for (const [name, programs] of Object.entries(CASES)) {
    const whole = TOGETHER.includes(name) ? [join(folder, "whole.png")] : items;
    const input = programs[0].effect === "paint" ? {} : { content: whole };
    const timed = programs.includes(wave) ? { timeMs: 250 } : {};
    const given = { appPlatform: "macOS", library: source, programs, width: 84, height: 40, scale: 2, ...input, ...timed };
    const run = runShaders(host, given);
    if (run.reason) throw new Error(`${name}: ${run.reason}`);
    const app = readFileSync(join(folder, `app-${name}.png`));
    const mine = join(folder, `run-${name}.png`);
    writeFileSync(mine, run.png);
    const off = JSON.parse(execFileSync(binary, ["compare", mine, join(folder, `app-${name}.png`)], { encoding: "utf8" }));
    console.log(name, off);
    // The content comes as pictures of 8 bits, which a shader then reads between the pixels.
    if (off.largest > 3) process.exitCode = 1;
    out.cases[name] = run.drawing;
    files[run.drawing.commands[0].image.asset] = run.png;
    files[`app-${name}.png`] = app;
  }
  if (process.argv.includes("--write")) {
    const to = path("fixtures/native-shaders");
    rmSync(to, { recursive: true, force: true });
    mkdirSync(to, { recursive: true });
    for (const [name, bytes] of Object.entries(files)) writeFileSync(join(to, name), bytes);
    writeFileSync(join(to, "drawings.json"), `${JSON.stringify(out, null, 2)}\n`);
  }
} finally {
  host.close();
  rmSync(folder, { recursive: true });
}
