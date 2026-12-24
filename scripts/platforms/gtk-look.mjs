// Writes what the GTK reference host measured of GTK's own theme, without libadwaita, into
// rules/controls/gtk.v1.json (scripts/platforms/gtk-default-look). It extends no other look:
// every color of the theme differs from those of `adwaita`, so no entry of it draws the same. A
// kind the host does not draw is not in the table.
//
//   node scripts/platforms/gtk-look.mjs            compare with the recorded table
//   node scripts/platforms/gtk-look.mjs --write    write the table
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { written } from "./adwaita-look.mjs";
import { CONTROLS, GLYPHS } from "./gtk-default-look/controls.mjs";
import { BoxFacts } from "./gtk-default-look/facts.mjs";
import { colorsOf } from "./gtk-default-look/tokens.mjs";

const path = (relative) => fileURLToPath(new URL(`../../${relative}`, import.meta.url));
const MEASURED = path("rules/controls/measured/gtk-default.v1.json");
const OUTPUT = path("rules/controls/gtk.v1.json");

/// The text styles, whose sizes GTK answers in the host.
function textStyles(facts) {
  const style = (id, at) => ({ style: facts.font(id, at), source: "measured" });
  return { body: style("text-label"), bold: style("title-bar"), heading: style("alert-dialog-info"), small: style("progress-bar-text"), head: style("table") };
}

export function table(measured) {
  const facts = new BoxFacts(measured, {});
  facts.colors = { window: { ...measured.colors.window, source: "measured" }, ...colorsOf(facts) };
  return JSON.parse(JSON.stringify({
    schemaVersion: 1,
    look: "gtk",
    system: `GTK ${measured.system.gtk}`,
    base: { fontFamily: '"Adwaita Sans", "Cantarell"', pixelSnapping: "text-point", textWidthRounding: "whole", fontMetricsRounding: "none" },
    sources: {
      measured: "rules/controls/measured/gtk-default.v1.json (scripts/platforms/gtk-host with DUI_GTK_THEME=gtk)",
      drawn: "scripts/platforms/gtk-default-look/controls.mjs: plain geometry at the ends and strokes the host measured; no icon is copied",
      palette: "https://developer.gnome.org/hig/reference/palette.html",
    },
    colors: facts.colors,
    text: textStyles(facts),
    glyphs: GLYPHS,
    controls: Object.fromEntries(Object.entries(CONTROLS).sort(([a], [b]) => a.localeCompare(b)).map(([kind, build]) => [kind, build(facts)])),
  }));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const text = `${written(table(JSON.parse(readFileSync(MEASURED, "utf8"))))}\n`;
  if (process.argv.includes("--write")) {
    writeFileSync(OUTPUT, text);
    console.log("wrote rules/controls/gtk.v1.json");
  } else {
    const same = readFileSync(OUTPUT, "utf8") === text;
    console.log(same ? "gtk look: same as generated" : "gtk look: differs from the measured file");
    process.exitCode = same ? 0 : 1;
  }
}
