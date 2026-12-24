// Records what the GTK reference host (scripts/platforms/gtk-host) measured in
// rules/controls/measured/gtk.v1.json. Opt-in: the host needs Linux, so it runs elsewhere, and
// this script reads the folder it wrote (default target/gtk-host): `facts-*.json`, `pictures`,
// `fonts` and `packages.txt`. On a Linux machine:
//
//   scripts/platforms/gtk-host/setup.sh ROOT      unpack Ubuntu with GTK 4 and libadwaita
//   scripts/platforms/gtk-host/run.sh ROOT OUT    draw the cases into OUT
//
// Then, on any machine with OUT copied to target/gtk-host:
//
//   node scripts/platforms/gtk-controls.mjs [DIR]            compare with the recorded file
//   node scripts/platforms/gtk-controls.mjs [DIR] --write    record
//
// GTK's own theme, drawn with DUI_GTK_THEME=gtk, is read from target/gtk-default-host and
// recorded in rules/controls/measured/gtk-default.v1.json. The facts name their theme.
//
// The style cases, drawn with DUI_GTK_RUN=styles, are read from target/gtk-host/styles with
// --styles and recorded in rules/controls/measured/gtk-styles.v1.json.
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { pixelAt, readPng } from "../../adapters/render-gpui/scripts/png.mjs";
import { record } from "./appkit-controls.mjs";
import { more } from "./gtk-default-look/probes.mjs";
import { colorsOf, measure } from "./gtk-look/pictures.mjs";

const path = (relative) => fileURLToPath(new URL(`../../${relative}`, import.meta.url));
/// The recorded file of each theme the host draws.
const OUTPUTS = { libadwaita: "gtk", gtk: "gtk-default" };

/// The facts of every share of the host's run. The two scales must agree: a size that GTK
/// lays out in whole pixels of the screen would differ.
export function hostFacts(dir) {
  const files = readdirSync(dir).filter((name) => /^facts-\d-\d+\.json$/.test(name)).sort();
  const read = files.map((name) => JSON.parse(readFileSync(join(dir, name), "utf8")));
  if (!read.length) throw new Error(`${dir} has no facts-*.json; run scripts/platforms/gtk-host first`);
  const [one, two] = [1, 2].map((scale) => read.filter(({ system }) => system.scale === scale));
  const cases = Object.assign({}, ...one.map((share) => share.cases));
  const twice = Object.assign({}, ...two.map((share) => share.cases));
  for (const [id, { geometry }] of Object.entries(cases)) {
    const other = twice[id]?.geometry;
    if (JSON.stringify(other) !== JSON.stringify(geometry)) {
      console.warn(`${id}: 1x is ${JSON.stringify(geometry)} and 2x is ${JSON.stringify(other)}`);
    }
  }
  const system = { ...one[0].system, scales: [1, 2] };
  delete system.scale;
  delete system.scaleFactor;
  return { system, cases };
}

/// The nodes of a control without what a reader finds elsewhere.
function compactCase(dir, { id, ...one }, theme) {
  const { scenes, ...rest } = one;
  const light = JSON.stringify(scenes.light?.colors);
  const kept = {};
  for (const [name, scene] of Object.entries(scenes)) {
    const measured = measure(join(dir, "pictures", `${id}-${name}`), one, name, theme === "gtk" ? more : undefined);
    kept[name] = { ...(name === "light" || JSON.stringify(scene.colors) !== light ? { colors: scene.colors } : {}), measured };
  }
  return { ...rest, scenes: kept };
}

const packagesOf = (dir) => {
  const text = existsSync(join(dir, "packages.txt")) ? readFileSync(join(dir, "packages.txt"), "utf8") : "";
  return Object.fromEntries(text.trim().split("\n").map((line) => line.split(/\s+/)));
};

const colorText = (parts) => `#${parts.map((part) => part.toString(16).padStart(2, "0")).join("")}`;

/// The style cases of a run: their elements with the facts that GTK was given.
function styles(dir) {
  const [one, two] = [1, 2].map((scale) => JSON.parse(readFileSync(join(dir, `styles-${scale}.json`), "utf8")));
  for (const [id, { geometry }] of Object.entries(one.cases)) {
    if (JSON.stringify(two.cases[id]?.geometry) !== JSON.stringify(geometry)) console.warn(`${id}: the two scales differ`);
  }
  const system = { ...one.system, scales: [1, 2] };
  delete system.scale;
  delete system.scaleFactor;
  // The window is all there is in the corner of a picture.
  const corner = (scheme) => colorText(pixelAt(readPng(join(dir, "pictures", `${Object.keys(one.cases)[0]}-${scheme}@1x.png`)), 0, 0));
  return {
    schemaVersion: 1,
    source: `Measured by scripts/platforms/gtk-host on ${system.os}, GTK ${system.gtk}`,
    system: { ...system, packages: packagesOf(dir) },
    colors: { window: { light: corner("light"), dark: corner("dark") } },
    cases: one.cases,
  };
}

function document(dir) {
  const { system, cases } = hostFacts(dir);
  const ids = Object.keys(cases).sort();
  const toolkit = [`GTK ${system.gtk}`, ...(system.libadwaita ? [`libadwaita ${system.libadwaita}`] : [])].join(", ");
  return {
    schemaVersion: 1,
    source: `Measured by scripts/platforms/gtk-host on ${system.os}, ${toolkit}`,
    system: { ...system, packages: packagesOf(dir) },
    colors: colorsOf(join(dir, "pictures")),
    cases: Object.fromEntries(ids.map((id) => [id, compactCase(dir, cases[id], system.theme)])),
  };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const given = process.argv.slice(2).find((one) => !one.startsWith("--"));
  if (process.argv.includes("--styles")) {
    record("gtk-styles", path("rules/controls/measured/gtk-styles.v1.json"), styles(given ?? path("target/gtk-host/styles")));
    process.exit();
  }
  const dirs = given ? [given] : ["target/gtk-host", "target/gtk-default-host"].map(path).filter(existsSync);
  if (!dirs.length) throw new Error("target/gtk-host does not exist; run scripts/platforms/gtk-host first");
  for (const dir of dirs) {
    const facts = document(dir);
    const name = OUTPUTS[facts.system.theme];
    record(name, path(`rules/controls/measured/${name}.v1.json`), facts);
  }
}
