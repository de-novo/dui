// Finds the shaders of a small app in its code, runs them and compares the pictures with those
// the app draws itself, on macOS and as an iOS app on this Mac (Mac Catalyst). With --write it
// records them in fixtures/native-shaders. It needs a Mac with Xcode, and shows no window.
//
//   node scripts/platforms/shader-proof.mjs [--write]
import { execFile, execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { shaderUses } from "./shader-calls.mjs";
import { runUse } from "./shader-pictures.mjs";
import { openShaderHost } from "./shader-run.mjs";
import { typedTrees } from "./swift-ast.mjs";

const path = (name) => fileURLToPath(new URL(`../../${name}`, import.meta.url));
const [metal, app] = ["metal", "swift"].map((kind) => path(`scripts/platforms/shader-proof.${kind}`));
const SIZE = { width: 84, height: 40, scale: 2 };
// The pictures of shader-proof.swift, in the order of its calls.
const NAMES = ["color", "grouped", "distortion", "layer", "chain", "canvas-color", "canvas-color-layer", "canvas-layer", "canvas-distortion", "canvas-paint", "image", "dithered", "paint"];
/** The cases whose content SwiftUI composites before the shader. */
const TOGETHER = ["grouped", "canvas-color-layer"];

const run = (command, ...args) => execFileSync(command, args, { encoding: "utf8" });
const start = promisify(execFile);

/** Builds the app and its shaders for a target and lets it draw its pictures. */
async function draw(folder, name, swiftFlags = [], metalFlags = []) {
  const [library, binary, out] = [`${name}.metallib`, name, `${name}-pictures`].map((one) => join(folder, one));
  mkdirSync(out);
  await start("xcrun", ["metal", ...metalFlags, "-o", library, metal]);
  await start("xcrun", ["swiftc", "-parse-as-library", ...swiftFlags, app, "-o", binary]);
  run(binary, library, out);
  return { binary, out };
}

function catalyst(folder) {
  const sdk = run("xcrun", "--show-sdk-path").trim();
  const frameworks = join(sdk, "System/iOSSupport/System/Library/Frameworks");
  const target = ["-target", "arm64-apple-ios17.0-macabi", "-sdk", sdk, "-Fsystem", frameworks];
  return draw(folder, "catalyst", target, ["-target", "air64-apple-ios17.0-macabi"]);
}

/** The uses in the app's code, with the two values that it reads when it runs. */
function usesOf(trees, item) {
  const find = (values) => shaderUses(trees, { platform: "macOS", values });
  const values = {};
  for (const given of [metal, item]) {
    const at = find(values).flatMap(({ gaps }) => gaps)[0]?.at;
    if (at) values[at] = given;
  }
  return find(values);
}

const folder = realpathSync(mkdtempSync(join(tmpdir(), "shader-proof-")));
const host = openShaderHost();
try {
  const [{ binary, out: pictures }, { out: ios }] = await Promise.all([draw(folder, "macos"), catalyst(folder)]);
  const compare = (a, b) => JSON.parse(run(binary, "compare", a, b));
  const items = [0, 1, 2].map((item) => join(pictures, `item-${item}.png`));
  const trees = typedTrees({ sources: [app], platform: "macOS", flags: ["-parse-as-library"] });
  const uses = usesOf(trees, items[1]);
  if (uses.length !== NAMES.length) throw new Error(`the app has ${uses.length} shaders and not ${NAMES.length}`);
  const out = { width: SIZE.width, height: SIZE.height, cases: {} };
  const files = {};
  for (const [at, use] of uses.entries()) {
    const name = NAMES[at];
    const content = TOGETHER.includes(name) ? [join(pictures, "whole.png")] : items;
    const timed = use.programs.some((program) => program.function === "wave") ? { timeMs: 250 } : {};
    const { reason, png, drawing, commands } = runUse(host, use, { appPlatform: "macOS", content, ...SIZE, ...timed });
    if (reason) throw new Error(`${name}: ${reason}`);
    const mine = join(folder, `run-${name}.png`);
    writeFileSync(mine, png);
    const own = join(pictures, `app-${name}.png`);
    const off = { ...compare(mine, own), iOS: compare(own, join(ios, `app-${name}.png`)).largest };
    console.log(name, off);
    // The content comes as pictures of 8 bits, which a shader then reads between the pixels.
    if (off.largest > 3 || off.iOS > 0) process.exitCode = 1;
    out.cases[name] = drawing ?? { source: "swiftui-graphics-context", width: SIZE.width, height: SIZE.height, commands };
    files[out.cases[name].commands[0].image.asset] = png;
    files[`app-${name}.png`] = readFileSync(own);
  }
  if (process.argv.includes("--write")) {
    const to = path("fixtures/native-shaders");
    for (const name of Object.keys(files)) rmSync(join(to, name), { force: true });
    mkdirSync(to, { recursive: true });
    for (const [name, bytes] of Object.entries(files)) writeFileSync(join(to, name), bytes);
    const calls = typedTrees({ sources: [join(to, "calls.swift")], platform: "macOS" });
    writeFileSync(join(to, "calls.json"), `${JSON.stringify(calls)}\n`);
    writeFileSync(join(to, "drawings.json"), `${JSON.stringify(out, null, 2)}\n`);
  }
} finally {
  host.close();
  rmSync(folder, { recursive: true });
}
