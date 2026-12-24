// Finds the Core Image recipes of a small app in its code, runs them and compares the pictures
// with those AppKit draws for the app itself: as a representation, in an image view and as an
// image, each in its own size, twice as large and stretched.
// With --write it records them in fixtures/native-core-image. It needs a Mac with Xcode, and
// shows no window.
//
//   node scripts/platforms/core-image-proof.mjs [--write]
import { execFileSync } from "node:child_process";
import { copyFileSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { ownFolder } from "./confined.mjs";
import { coreImageUses } from "./core-image-calls.mjs";
import { runRecipe } from "./core-image-pictures.mjs";
import { openCoreImageHost, representation } from "./core-image-run.mjs";
import { typedTrees } from "./swift-ast.mjs";

const path = (name) => fileURLToPath(new URL(`../../${name}`, import.meta.url));
const FIXTURES = path("fixtures/native-core-image");
const [app, picture] = ["calls.swift", "dots.png"].map((name) => join(FIXTURES, name));
/** The recipes that cannot run from the code alone, and what the running app would say. */
const STATE = { "s:3App8PicturesC4blurSdvp": 3 };
const CHANGED = ["passedOn"];

const folder = ownFolder("core-image-proof");
const host = openCoreImageHost();
const run = (...args) => execFileSync(join(folder, "proof"), args, { encoding: "utf8" });
try {
  execFileSync("xcrun", ["swiftc", "-parse-as-library", app, path("scripts/platforms/core-image-proof.swift"), "-o", join(folder, "proof")]);
  copyFileSync(picture, join(folder, "dots.png"));
  const names = run("draw", folder).trim().split(" ");
  const trees = typedTrees({ sources: [app], platform: "macOS" });
  // The tree is changed as it is read, so the record is taken before.
  const recorded = `${JSON.stringify(trees)}\n`;
  const uses = coreImageUses(trees, { platform: "macOS", values: STATE });
  if (uses.length !== names.length) throw new Error(`the app has ${uses.length} recipes and not ${names.length}`);
  const files = {};
  const cases = {};
  for (const [at, use] of uses.entries()) {
    const name = names[at];
    const images = { "default/dots.png": picture };
    const { reason, png, execution } = runRecipe(host, use, { appPlatform: "macOS", images });
    if (CHANGED.includes(name) !== Boolean(reason)) throw new Error(`${name}: ${reason ?? "it ran, but its filter is changed elsewhere"}`);
    if (reason) continue;
    writeFileSync(join(folder, `run-${name}-extent.png`), png);
    writeFileSync(join(folder, `run-${name}-origin.png`), runRecipe(host, use, { appPlatform: "macOS", images, fromOrigin: true }).png);
    cases[name] = representation(execution);
    files[`asset-${execution.sha256}.png`] = png;
    files[`app-${name}.png`] = readFileSync(join(folder, `app-${name}.png`));
  }
  const off = JSON.parse(run("compare", folder));
  console.table(off);
  if (Object.keys(off).length !== Object.keys(cases).length || Object.values(off).some((ways) => Object.values(ways).some((one) => one > 1)))
    throw new Error("a picture differs from the one the app draws");
  if (process.argv.includes("--write")) {
    for (const [name, bytes] of Object.entries(files)) writeFileSync(join(FIXTURES, name), bytes);
    writeFileSync(join(FIXTURES, "calls.json"), recorded);
    writeFileSync(join(FIXTURES, "drawings.json"), `${JSON.stringify({ cases }, null, 2)}\n`);
  }
} finally {
  host.close();
  rmSync(folder, { recursive: true });
}
