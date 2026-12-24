// Writes what the GTK reference host measured into rules/controls/adwaita.v1.json, the look of
// GTK 4 with libadwaita: the colors, the font, the text styles, the marks and every kind of
// control the host drew (scripts/platforms/gtk-look). The other kinds of the table are written
// by hand from the documentation, with the colors measured here, and say that they are not
// measured.
//
//   node scripts/platforms/adwaita-look.mjs            compare with the recorded table
//   node scripts/platforms/adwaita-look.mjs --write    write the table
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { ALIKE, CONTROLS } from "./gtk-look/controls.mjs";
import { Facts } from "./gtk-look/facts.mjs";
import { GLYPHS } from "./gtk-look/glyphs.mjs";
import { colorsOf } from "./gtk-look/tokens.mjs";

const path = (relative) => fileURLToPath(new URL(`../../${relative}`, import.meta.url));
const MEASURED = path("rules/controls/measured/gtk.v1.json");
const OUTPUT = path("rules/controls/adwaita.v1.json");
export const UNMEASURED = { what: "The reference host does not draw this kind; its colors are those of the kinds it draws" };

function textStyles(facts) {
  const style = (id, at) => ({ style: facts.font(id, at), source: "measured" });
  return { body: style("text-label"), bold: style("button"), heading: style("alert-dialog-info"), small: style("progress-bar-text"), head: style("table") };
}

/// An entry without the keys that builders leave undefined.
const clean = (entry) => JSON.parse(JSON.stringify(entry));

export function table(measured, known) {
  const facts = new Facts(measured, {});
  facts.colors = { window: { ...measured.colors.window, source: "measured" }, ...colorsOf(facts) };
  const controls = { ...known.controls };
  for (const [kind, build] of Object.entries(CONTROLS)) controls[kind] = clean(build(facts));
  for (const [kind, [other, change]] of Object.entries(ALIKE)) {
    const entry = structuredClone(change(controls[other]));
    controls[kind] = { ...entry, open: [...(entry.open ?? []), UNMEASURED] };
  }
  for (const [kind, { source, open }] of Object.entries(controls)) {
    if (source !== "measured" && !open?.some(({ what }) => what === UNMEASURED.what)) throw new Error(`${kind} does not say that it is not measured`);
  }
  return {
    schemaVersion: known.schemaVersion,
    look: known.look,
    system: `GTK ${measured.system.gtk} with libadwaita ${measured.system.libadwaita}`,
    base: { fontFamily: '"Adwaita Sans", "Cantarell"', pixelSnapping: "text-point", textWidthRounding: "whole" },
    sources: known.sources,
    colors: facts.colors,
    text: { ...known.text, ...textStyles(facts) },
    glyphs: GLYPHS,
    controls: Object.fromEntries(Object.entries(controls).sort(([a], [b]) => a.localeCompare(b))),
  };
}

/// JSON with every value that fits on a line of 120 characters on one line.
export function written(value, indent = "", room = 120) {
  const flat = JSON.stringify(value, null, 1).replace(/\n\s*/g, " ").replace(/([[{]) /g, "$1").replace(/ ([\]}])/g, "$1");
  if (indent.length + flat.length <= room || !value || typeof value !== "object") return flat;
  const inner = `${indent}  `;
  const [open, close] = Array.isArray(value) ? "[]" : "{}";
  const items = Array.isArray(value)
    ? value.map((one) => written(one, inner, room - 1))
    : Object.entries(value).map(([key, one]) => {
        const name = `${JSON.stringify(key)}: `;
        return name + written(one, inner, room - 1 - name.length);
      });
  return `${open}\n${items.map((item) => inner + item).join(",\n")}\n${indent}${close}`;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const read = (file) => JSON.parse(readFileSync(file, "utf8"));
  const text = `${written(table(read(MEASURED), read(OUTPUT)))}\n`;
  if (process.argv.includes("--write")) {
    writeFileSync(OUTPUT, text);
    console.log("wrote rules/controls/adwaita.v1.json");
  } else {
    const same = readFileSync(OUTPUT, "utf8") === text;
    console.log(same ? "adwaita look: same as generated" : "adwaita look: differs from the measured file");
    process.exitCode = same ? 0 : 1;
  }
}
