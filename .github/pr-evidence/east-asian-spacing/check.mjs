// Check geometry and visible changes independently of the raw raster differences.
// The reset, supplementary digit and trim-start probes stay in the report as open controls.
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";

function table(name) {
  const file = path.join(process.argv[2] ?? import.meta.dirname, name + ".tsv");
  const [header, ...data] = fs.readFileSync(file, "utf8").trimEnd().split("\n");
  const fields = header.split("\t");
  return data.map((row) => {
    const parts = row.split("\t");
    assert.equal(parts.length, fields.length, row);
    return Object.fromEntries(fields.map((key, i) => [key, parts[i]]));
  });
}
const lines = table("lines");
const effects = table("effects");
const values = table("values");
const screens = table("screens");
const controls = table("controls");
const verified = {
  "trim-normal": "textSpacingTrim=normal",
  "trim-all": "textSpacingTrim=space-all",
  "trim-first": "textSpacingTrim=space-first",
  "edge-text": "textBoxEdge=text text",
  "edge-cap": "textBoxEdge=cap alphabetic",
  "edge-ex": "textBoxEdge=ex alphabetic",
  "edge-alphabetic": "textBoxEdge=text alphabetic",
};
for (const width of ["390", "1440"]) {
  const page = (name) => (r) => r.width === width && r.case === name;
  for (const [name, expected] of Object.entries(verified)) {
    const label = width + " " + name;
    assert(values.find(page(name))?.model.split("|").includes(expected), label);
    const effect = effects.find((r) => page(name)(r) && r.control.endsWith("-omitted"));
    const changes = name !== "trim-normal" && name !== "edge-text";
    assert.equal(Number(effect.original) > 0, changes, label + " Chrome effect");
    assert.equal(Number(effect.gpui) > 0, changes, label + " GPUI effect");
    const screen = screens.find(page(name));
    const paragraphs = lines.filter(page(name));
    assert.equal(paragraphs.length, name.startsWith("edge-") ? 3 : 8, label);
    assert.equal(screen.marks24, "0", label + " neighborhood differences");
    for (const row of paragraphs) {
      assert.equal(row.visible.replaceAll("|", ""), row.original, label);
      // Blink exposes CSS pixels in layout units of 1/64px.
      assert.equal(
        Math.round(Number(row.height) * 64) / 64,
        Number(row.chromeHeight),
        label + " height",
      );
      if (name.startsWith("trim-") && row.row !== "7") {
        // The seven CJK-only rows have integral cell advances. <br> contributes a zero-width rectangle.
        const expectedWidths = row.chromeRanges
          .split(",")
          .map(Number)
          .filter((x) => x !== 0);
        assert.deepEqual(
          row.extents.split(",").map(Number),
          expectedWidths,
          label + " row " + row.row,
        );
      }
    }
  }
  // Distinguish omitted, inherited and explicitly reset values even with an enabled parent.
  const matrix = controls.filter((r) => r.width === width && r.property === "autospace");
  assert.equal(matrix.length, 30);
  for (const row of matrix) {
    const inherited = row.parent === "normal" ? "normal" : "no-autospace";
    const expected = ["initial", "no-autospace"].includes(row.child)
      ? "no-autospace"
      : row.child === "normal"
        ? "normal"
        : inherited;
    assert.equal(row.computed, expected, JSON.stringify(row));
    const off = matrix.find((r) => r.parent === row.parent && r.child === "no-autospace");
    for (const key of ["A", "B", "C", "D", "E", "F"]) {
      const space = expected === "normal" && ["A", "B", "C"].includes(key);
      assert.equal(Number(row[key]) - Number(off[key]), space ? 6 : 0, JSON.stringify(row));
    }
  }
  for (const name of [
    "scripts-normal",
    "mixed-initial",
    "scripts-initial",
    "trim-start",
    "alternate",
  ]) {
    assert(screens.some(page(name)), name);
    console.log(width, name, "diagnostic raw RGB pixels", screens.find(page(name)).rawPixels);
  }
}
console.log("Trim and box-edge controls passed for both viewports.");
