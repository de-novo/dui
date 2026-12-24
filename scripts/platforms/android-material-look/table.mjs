// Builds the look tables of Material Components for Android, the one of Material 3 and the one
// of the design before it, from what the Android reference host recorded.
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { written } from "../adwaita-look.mjs";
import { ViewFacts } from "../android-look/facts.mjs";

const path = (relative) =>
  fileURLToPath(new URL(`../../../${relative}`, import.meta.url));
const table = (look) => path(`rules/controls/${look}.v1.json`);
const read = (file) => JSON.parse(readFileSync(file, "utf8"));

/// A text view rounds the advance of each glyph to a pixel of the screen, and the spacing of
/// letters stands only between them. What centers a text drops the half pixel that is left over.
const TEXT = {
  glyphAdvanceRounding: "device-pixel",
  textWidthRounding: "device-pixel",
  letterSpacingEdges: "trim",
  pixelSnapping: "text-pixel",
};

/// The glyphs of `tables` that `controls` draw and the names in `known` do not give; the first
/// table that has one gives it.
function borrowed(controls, known, tables) {
  const used = JSON.stringify(controls).replaceAll(/"name":"[^"]*"/g, "");
  const glyphs = Object.assign({}, ...tables.toReversed().map((one) => one.glyphs));
  return Object.fromEntries(
    Object.entries(glyphs)
      .filter(([name]) => !known.has(name) && used.includes(`"${name}"`))
      .map(([name, glyph]) => [name, { ...glyph, source: "drawn" }]),
  );
}

/// The table of one design. `from` names the looks whose entries its builders start from.
export function buildLook(design, measured) {
  const { material3, ...others } = Object.fromEntries(
    Object.entries(design.from).map(([name, look]) => [name, read(table(look))]),
  );
  const colors = design.colorsOf(measured);
  const facts = new ViewFacts(measured, { ...material3.colors, ...colors });
  const entries = Object.fromEntries(
    Object.entries(others).map(([name, one]) => [name, one.controls]),
  );
  const from = { base: material3.controls, ...entries, facts };
  const controls = Object.fromEntries(
    Object.entries(design.controls).map(([kind, make]) => [
      kind,
      { ...make(from), source: "measured" },
    ]),
  );
  // Android rounds to the pixels of the screen, not to whole dp.
  for (const { root } of Object.values(controls)) delete root.style.pixelSnapping;
  const known = new Set([material3, design].flatMap(({ glyphs }) => Object.keys(glyphs)));
  const glyphs = { ...borrowed(controls, known, Object.values(others)), ...design.glyphs };
  const [system] = measured.source.match(/Material Components for Android [\d.]+/);
  return JSON.parse(
    JSON.stringify({
      schemaVersion: 1,
      look: design.look,
      system: system + (design.name ?? ""),
      extends: "material3",
      base: TEXT,
      sources: design.sources,
      colors,
      text: design.textsOf(measured, material3),
      glyphs,
      controls,
    }),
  );
}

/// The table of one design from its recorded facts.
export const built = (design) =>
  buildLook(design, read(path(`rules/controls/measured/${design.look}.v1.json`)));

/// Writes the table, or tells whether the recorded one is what the facts give.
export function writeLook(design) {
  const text = `${written(built(design))}\n`;
  if (process.argv.includes("--write")) {
    writeFileSync(table(design.look), text);
    console.log(`wrote rules/controls/${design.look}.v1.json`);
    return;
  }
  const same = readFileSync(table(design.look), "utf8") === text;
  console.log(
    `${design.look} look: ${same ? "same as generated" : "differs from the measured file"}`,
  );
  process.exitCode = same ? 0 : 1;
}
