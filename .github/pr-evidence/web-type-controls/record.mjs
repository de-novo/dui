// Publish measurements only. Verdicts are written only by compare-chrome-pictures.
import fs from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
const [out, direct] = process.argv.slice(2);
const read = (file) => JSON.parse(fs.readFileSync(file));
function table(name, header, rows) {
  const lines = [header, ...rows].map((row) => row.join("\t"));
  fs.writeFileSync(join(out, name + ".tsv"), lines.join("\n") + "\n");
}
const { measurements } = read(join(direct, "measurements.json"));
const fields = [
  "w",
  "h",
  "group",
  "family",
  "property",
  "value",
  "style",
  "baseline",
  "wrong",
  "text",
  "supported",
  "computed",
  "lines",
  "difference",
  "score",
  "wrongDifference",
];
assert.equal(measurements.length, 192);
table(
  "source",
  fields,
  measurements.map((m) => fields.map((f) => m[f])),
);
if (process.argv.includes("--source-only")) process.exit(0);
const audit = read(join(out, "audit.json"));
const contrasts = ["removed", "wrong", "absent"];
const sides = ["chrome", "dui"];
table(
  "cells",
  [
    "width",
    "model",
    "comparison_px",
    ...sides.flatMap((s) =>
      contrasts.flatMap((c) => [s + "_" + c + "_rgb", s + "_" + c + "_score"]),
    ),
  ],
  audit.flatMap(({ w, evaluations }) =>
    evaluations.map((row) => [
      w,
      row.name,
      row.pixels,
      ...sides.flatMap((s) => contrasts.flatMap((c) => [row[s][c].rgb, row[s][c].score])),
    ]),
  ),
);
table(
  "controls",
  ["width", "control", "comparison_px", "lines", "direct_lines", "diagnostic"],
  audit.flatMap(({ w, interactions, broader, installedFallback }) => [
    [w, "installed/palette", "", "", "", JSON.stringify(installedFallback)],
    ...interactions.map((m) => [
      w,
      m.name,
      m.pixels,
      m.lines,
      m.sourceLines ?? "",
      m.diagnostic ? JSON.stringify(m.diagnostic) : "",
    ]),
    ...broader.map((m) => [w, m.name, m.pixels, "", "", ""]),
  ]),
);
for (const { w } of audit) {
  const manifest = read(join(out, "variants-" + w, "manifest.json"));
  const name = "style.fontVariantCaps--all-small-caps.json";
  const { removed, absent } = manifest.cells[name];
  for (const side of sides) {
    const dir = join(out, side);
    fs.mkdirSync(dir, { recursive: true });
    for (const phase of ["before", "after", "omitted"]) {
      const input =
        phase === "after"
          ? join(out, String(w), side, name + ".png")
          : join(
              out,
              String(w),
              "controls",
              side,
              (phase === "before" ? absent : removed) + ".png",
            );
      fs.copyFileSync(input, join(dir, w + "-" + phase + ".png"));
    }
  }
}
