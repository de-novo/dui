// Scan the complete originals. A section lists each run's starting x and colour.
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import assert from "node:assert/strict";

const [out, parent] = process.argv.slice(2);
function scan(path) {
  const image = readPng(path);
  const counts = new Map();
  let left = image.width,
    right = 0,
    top = image.height,
    bottom = 0;
  const line = [];
  for (let y = 0; y < image.height; y++) {
    let previous;
    for (let x = 0; x < image.width; x++) {
      const at = (x + y * image.width) * image.channels;
      const rgb = (image.pixels[at] << 16) + (image.pixels[at + 1] << 8) + image.pixels[at + 2];
      if (y === 16 && previous !== rgb) line.push(x + "#" + rgb.toString(16).padStart(6, "0"));
      previous = rgb;
      if (rgb === 0xffffff) continue;
      counts.set(rgb, (counts.get(rgb) ?? 0) + 1);
      left = Math.min(left, x);
      right = Math.max(right, x + 1);
      top = Math.min(top, y);
      bottom = Math.max(bottom, y + 1);
    }
  }
  const report = JSON.parse(readFileSync(path + ".json"));
  const solids = [...counts]
    .sort((a, b) => b[1] - a[1])
    .slice(0, 2)
    .map(([c, n]) => c.toString(16).padStart(6, "0") + "=" + n);
  return {
    rect: [left, top, right, bottom].join(","),
    black: counts.get(0) ?? 0,
    text: counts.get(0x111111) ?? 0,
    solids: solids.join(" "),
    scan: line.join(" "),
    advance: report.texts?.[0]?.width ?? "-",
  };
}
const rows = [
  [
    "width",
    "model",
    "engine",
    "bounds_exclusive",
    "black",
    "111111",
    "top_two_nonwhite",
    "advance",
    "y16",
  ],
];
for (const w of ["390", "1440"]) {
  for (const id of [
    "fontPalette--dark",
    "fontPalette--light",
    "fontPalette--normal",
    "fontSynthesisWeight--auto",
    "fontSynthesisWeight--none",
    "fontVariantCaps--all-small-caps",
  ]) {
    const name = "style." + id + ".json.png";
    for (const engine of ["chrome", "dui", "parent"]) {
      if (engine === "parent" && !parent) continue;
      const path = engine === "parent" ? join(parent, w, "dui", name) : join(out, w, engine, name);
      const r = scan(path);
      rows.push([w, id, engine, r.rect, r.black, r.text, r.solids, r.advance, r.scan]);
      if (engine === "dui" && id.startsWith("fontPalette")) {
        assert.equal(r.black, 0, id);
        assert.ok(r.text > 0, id);
        const ref = scan(join(out, w, "chrome", name));
        assert.equal(r.solids, ref.solids, id);
      }
    }
  }
}
writeFileSync(join(out, "geometry.tsv"), rows.map((row) => row.join("\t")).join("\n") + "\n");
