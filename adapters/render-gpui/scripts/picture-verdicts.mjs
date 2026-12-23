// The committed verdicts of the picture comparison (compare-chrome-pictures.mjs): for the
// model of each render cell, whether dui paints it as Chrome paints it through the web
// renderer. The GPUI column is derived from them, so its check needs no drawing.
//
// The file is kept small and stable: the Chrome and the options of the comparison, then
// one line per picture, sorted by name, with no times and no pixel counts.

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const adapterRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
export const verdictsPath = path.join(adapterRoot, "fixtures/picture-verdicts.json");

/** The options every comparison that writes verdicts runs with. */
export const VERDICT_OPTIONS = ["--line-height", "24"];

/** The verdict of one picture, in words that stay the same from run to run. */
export function pictureVerdict(row, equal) {
  if (row.undrawn) return `not drawn by Chrome: ${row.undrawn.join("; ")}`;
  if (equal) return "equal";
  if (row.pixels < 0) return `no picture: ${row.text.split("\n")[0]}`;
  return row.reported.length ? `differs; dui reports: ${row.reported.join("; ")}` : "differs";
}

export function readVerdicts(file = verdictsPath) {
  return fs.existsSync(file)
    ? JSON.parse(fs.readFileSync(file, "utf8"))
    : { chrome: "", options: VERDICT_OPTIONS, pictures: {} };
}

/** Writes the verdicts with one picture a line. */
export function writeVerdicts(verdicts, file = verdictsPath) {
  const names = Object.keys(verdicts.pictures).sort();
  const lines = names.map(
    (name, index) =>
      `  ${JSON.stringify(name)}: ${JSON.stringify(verdicts.pictures[name])}${index < names.length - 1 ? "," : ""}`,
  );
  const head = [
    "{",
    `"chrome": ${JSON.stringify(verdicts.chrome)},`,
    `"options": ${JSON.stringify(verdicts.options)},`,
    '"pictures": {',
  ].join("\n");
  fs.writeFileSync(file, `${head}\n${lines.join("\n")}\n}\n}\n`);
}
