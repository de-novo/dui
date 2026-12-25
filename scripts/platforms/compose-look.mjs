// Writes rules/controls/compose.v1.json, the look of Jetpack Compose's Material 3, from what
// the Compose reference host recorded in rules/controls/measured/compose.v1.json. The table
// extends `material3`: a kind Compose draws otherwise takes the `material3` entry and adds the
// colors and sizes Compose answers; every other kind comes from `material3`, and the expanded
// control names it as not measured for Compose.
//
//   node scripts/platforms/compose-look.mjs            compare with the recorded table
//   node scripts/platforms/compose-look.mjs --write    write the table
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { CONTROLS, glyphs, texts } from "./compose-look/controls.mjs";
import { Tokens } from "./compose-look/tokens.mjs";

const path = (relative) => fileURLToPath(new URL(`../../${relative}`, import.meta.url));
const MEASURED = path("rules/controls/measured/compose.v1.json");
const BASE = path("rules/controls/material3.v1.json");
const OUTPUT = path("rules/controls/compose.v1.json");

/// Whether a case got the minimum interactive size on a side it is smaller on. A composable
/// that is larger than its own frame otherwise holds a clickable one at its edge.
const padded = ({ frame, ownFrame }, size) => Boolean(ownFrame) && ["width", "height"].some((side) => frame[side] === size && ownFrame[side] < size);

/// Compose pads a clickable composable to `LocalMinimumInteractiveComponentSize`: a kind whose
/// cases the host measured larger than their own frame gets that minimum interactive size. A case
/// with a `tree` is one of the kind that its composable draws.
function interactiveSize(controls, measured, base) {
  const size = measured.system.minimumInteractiveComponentSize;
  for (const one of Object.values(measured.cases)) {
    if (one.tree) continue;
    const known = controls[one.kind] ?? base.controls[one.kind];
    if (!padded(one.geometry, size) || known.root.style.minInteractiveSize === size) continue;
    const entry = (controls[one.kind] ??= { ...structuredClone(base.controls[one.kind]), source: "measured" });
    entry.root.style.minInteractiveSize = size;
  }
}

/// Compose measures and places everything in whole pixels. A text takes the next whole one.
function wholePixels(controls) {
  for (const { root } of Object.values(controls)) root.style = { ...root.style, pixelSnapping: "round", textWidthRounding: "device-pixel" };
}

export function table(measured, base) {
  const tokens = new Tokens(base.colors);
  const own = texts(measured);
  const known = { ...base, text: { ...base.text, ...own } };
  const controls = Object.fromEntries(
    Object.entries(CONTROLS).map(([kind, build]) => [kind, build(base.controls[kind], measured, tokens, known)]),
  );
  interactiveSize(controls, measured, base);
  wholePixels(controls);
  return {
    schemaVersion: 1,
    look: "compose",
    system: measured.source.match(/Compose Multiplatform [\d.]+/)[0],
    extends: "material3",
    sources: {
      measured: "rules/controls/measured/compose.v1.json (scripts/platforms/compose-host)",
      floatingBar: "https://android.googlesource.com/platform/frameworks/support/+/refs/heads/androidx-main/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/FloatingNavigationBar.kt",
    },
    colors: tokens.table,
    text: own,
    glyphs: glyphs(measured),
    controls: Object.fromEntries(Object.entries(controls).sort(([a], [b]) => a.localeCompare(b))),
  };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const read = (file) => JSON.parse(readFileSync(file, "utf8"));
  const text = `${JSON.stringify(table(read(MEASURED), read(BASE)), null, 2)}\n`;
  if (process.argv.includes("--write")) {
    writeFileSync(OUTPUT, text);
    console.log("wrote rules/controls/compose.v1.json");
  } else {
    const same = readFileSync(OUTPUT, "utf8") === text;
    console.log(same ? "compose look: same as generated" : "compose look: differs from the measured file");
    process.exitCode = same ? 0 : 1;
  }
}
