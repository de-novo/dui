// Writes rules/controls/android-material.v1.json, the look of Material Components for Android,
// from what the Android reference host recorded of the library's views. The table extends
// `material3` and holds only the kinds that the library draws otherwise; for the newer slider
// and progress and for the parts of a text field it starts from the entries of `compose`.
//
//   node scripts/platforms/android-material-look.mjs            compare with the recorded table
//   node scripts/platforms/android-material-look.mjs --write    write the table
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { written } from "./adwaita-look.mjs";
import { ViewFacts } from "./android-look/facts.mjs";
import { CONTROLS, GLYPHS } from "./android-material-look/controls.mjs";
import { colorsOf, textsOf } from "./android-material-look/tokens.mjs";

const path = (relative) =>
  fileURLToPath(new URL(`../../${relative}`, import.meta.url));
const table = (look) => path(`rules/controls/${look}.v1.json`);
const MEASURED = path("rules/controls/measured/android-material.v1.json");
const OUTPUT = table("android-material");

const SOURCES = {
  measured:
    "rules/controls/measured/android-material.v1.json (scripts/platforms/android-host --material: the library's own views, drawn by layoutlib)",
  drawn:
    "scripts/platforms/android-material-look/controls.mjs: plain geometry at the places the host shows",
};

export function build(measured, { material3, compose, views }) {
  const colors = colorsOf(measured);
  const facts = new ViewFacts(measured, { ...material3.colors, ...colors });
  const from = {
    base: material3.controls,
    compose: compose.controls,
    views: views.controls,
    facts,
  };
  const controls = Object.fromEntries(
    Object.entries(CONTROLS).map(([kind, make]) => [
      kind,
      { ...make(from), source: "measured" },
    ]),
  );
  // Android rounds to the pixels of the screen, not to whole dp.
  for (const { root } of Object.values(controls))
    delete root.style.pixelSnapping;
  const used = JSON.stringify(controls);
  const borrowed = Object.fromEntries(
    Object.entries(compose.glyphs)
      .filter(([name]) => used.includes(`"glyph":"${name}"`))
      .map(([name, glyph]) => [name, { ...glyph, source: "drawn" }]),
  );
  return JSON.parse(
    JSON.stringify({
      schemaVersion: 1,
      look: "android-material",
      system: measured.source.match(
        /Material Components for Android [\d.]+/,
      )[0],
      extends: "material3",
      sources: SOURCES,
      colors,
      text: textsOf(measured, material3),
      glyphs: { ...borrowed, ...GLYPHS },
      controls,
    }),
  );
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const read = (file) => JSON.parse(readFileSync(file, "utf8"));
  const text = `${written(build(read(MEASURED), { material3: read(table("material3")), compose: read(table("compose")), views: read(table("android-views")) }))}\n`;
  if (process.argv.includes("--write")) {
    writeFileSync(OUTPUT, text);
    console.log("wrote rules/controls/android-material.v1.json");
  } else {
    const same = readFileSync(OUTPUT, "utf8") === text;
    console.log(
      same
        ? "android-material look: same as generated"
        : "android-material look: differs from the measured file",
    );
    process.exitCode = same ? 0 : 1;
  }
}
