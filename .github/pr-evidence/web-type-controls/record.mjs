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
for (const width of [390, 1440]) {
  const rows = measurements.filter((m) => m.w === width);
  assert.equal(rows.length, 96);
  for (const m of rows) {
    if (m.group === 4) {
      // Position has no observable effect. Suppression only changes a
      // request when the font needs synthetic capitals.
      const synthetic = m.property === "font-synthesis-small-caps" && m.family === "Boxes";
      if (synthetic) assert.ok(m.score > 8);
      else assert.equal(m.difference, 0);
    }
    if (m.group === 5 && m.property === "font-feature-settings") {
      if (m.family === "Boxes") assert.equal(m.difference, 0);
      else assert.ok(m.score > 8);
    }
    if (m.group === 5 && m.property === "font-synthesis-style" && m.value === "none")
      assert.ok(m.score > 8);
    if (m.group === 10 && m.family === "Palette") assert.ok(m.score > 8);
    if (m.group === 11 && m.style.endsWith("90px")) assert.ok(m.score > 8);
  }
}
table(
  "source",
  fields,
  measurements.map((m) => fields.map((f) => m[f])),
);
if (process.argv.includes("--source-only")) process.exit(0);
const audit = read(join(out, "audit.json"));
// One compiled input can contribute to several properties. Preserve the
// matrix's input identities independently of the pictures a property has.
const matrix = read("rules/support-matrix.v1.json");
const properties = matrix.modelProperties.filter((p) =>
  /^font(VariantCaps|Palette|Synthesis(Weight|Style|SmallCaps|Position))$/.test(p.property),
);
assert.equal(properties.length, 6);
const models = audit[0].evaluations.map((row) => row.name);
for (const view of audit)
  assert.deepEqual(
    view.evaluations.map((row) => row.name),
    models,
  );
table(
  "inputs",
  ["property", "effective_chrome_inputs", "picture_forms"],
  properties.map((p) => {
    const prefix = "style." + p.property + "--";
    const pictures = models
      .filter((model) => model.startsWith(prefix))
      .map((model) => model.slice(prefix.length, -5));
    return [p.property, p.effectiveChromeCssInputNames.join(" "), pictures.join(" ") || "-"];
  }),
);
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
  "fallbacks",
  [
    "width",
    "control",
    "codepoints",
    "advance",
    "palette_score",
    "rgb_vs_AB",
    "warning",
    "comparison_px",
  ],
  audit.flatMap(({ w, mixed }) =>
    Object.entries(mixed).map(([id, m]) => [
      w,
      id,
      [...m.text].map((ch) => ch.codePointAt(0).toString(16)).join(" "),
      m.width,
      m.score,
      m.removed,
      m.warning,
      m.comparison,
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
      m.diagnostic ? JSON.stringify(m.diagnostic) : "-",
    ]),
    ...broader.map((m) => [w, m.name, m.pixels, "", "", "-"]),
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
