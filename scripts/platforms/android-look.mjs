// Writes what the Android reference host measured into rules/controls/android-views.v1.json, the
// look of Android's own views: the colors of Theme.DeviceDefault and every kind of view the host
// drew (scripts/platforms/android-look). The other kinds of the table are written by hand from
// the published values of the framework and take the colors measured here.
//
//   node scripts/platforms/android-look.mjs            compare with the recorded table
//   node scripts/platforms/android-look.mjs --write    write the table
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { written } from "./adwaita-look.mjs";
import { CONTROLS } from "./android-look/controls.mjs";
import { ViewFacts } from "./android-look/facts.mjs";
import { GLYPHS } from "./android-look/glyphs.mjs";
import { colorsOf } from "./android-look/tokens.mjs";

const path = (relative) => fileURLToPath(new URL(`../../${relative}`, import.meta.url));
const MEASURED = path("rules/controls/measured/android.v1.json");
const OUTPUT = path("rules/controls/android-views.v1.json");

const SOURCES = {
  measured: "rules/controls/measured/android.v1.json (scripts/platforms/android-host: the framework's own views, drawn by layoutlib)",
  drawn: "scripts/platforms/android-look/glyphs.mjs: plain geometry at the places the host measured",
};

export function table(measured, known) {
  const colors = { ...known.colors, ...colorsOf(measured) };
  const facts = new ViewFacts(measured, colors);
  const built = Object.fromEntries(Object.entries(CONTROLS).map(([kind, build]) => [kind, build(facts)]));
  return JSON.parse(JSON.stringify({ ...known, sources: { ...known.sources, ...SOURCES }, colors, glyphs: { ...known.glyphs, ...GLYPHS }, controls: { ...known.controls, ...built } }));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const recorded = readFileSync(OUTPUT, "utf8");
  const text = `${written(table(JSON.parse(readFileSync(MEASURED, "utf8")), JSON.parse(recorded)))}\n`;
  if (process.argv.includes("--write")) {
    writeFileSync(OUTPUT, text);
    console.log("wrote rules/controls/android-views.v1.json");
  } else {
    const same = recorded === text;
    console.log(same ? "android-views look: same as generated" : "android-views look: differs from the measured file");
    process.exitCode = same ? 0 : 1;
  }
}
