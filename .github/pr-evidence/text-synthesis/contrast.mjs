import assert from "node:assert/strict";
import path from "node:path";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { marks, exactMarks } from "../../../adapters/render-gpui/scripts/picture-diff.mjs";

// A one-pixel neighborhood can conceal a stroke that is too thick. Measure
// the same glyphs against the browser at fixed coordinates as well.
const out = process.argv[2];
const sum = (mask) => mask.reduce((a, b) => a + b, 0);
function measure(a, b) {
  let error = 0;
  for (let i = 0; i < a.width * a.height; i++) {
    for (let c = 0; c < 3; c++) {
      error += Math.abs(a.pixels[i * a.channels + c] - b.pixels[i * b.channels + c]);
    }
  }
  return [sum(marks(a, b, 24)), sum(exactMarks(a, b, 24)), error];
}

console.log(
  [
    "width",
    "page",
    "removedMarks24",
    "removedExact24",
    "removedRGB",
    "declaredMarks24",
    "declaredExact24",
    "declaredRGB",
  ].join("\t"),
);
for (const [w, h] of [
  [390, 844],
  [1440, 920],
]) {
  for (const family of ["solo", "single", "complete"]) {
    for (const [kind, axis, top] of [
      ["bold", "Weight", 272],
      ["italic", "Style", 336],
    ]) {
      const page = family + "-" + kind;
      function row(stage, source) {
        const file = out
          ? path.join(out, String(w), source + ".png")
          : path.join(import.meta.dirname, w + "x" + h, page + "-" + stage + ".png");
        const img = readPng(file);
        assert.deepEqual([img.width, img.height], [w, h]);
        const stride = w * img.channels;
        return {
          ...img,
          height: 64,
          pixels: img.pixels.subarray(top * stride, (top + 64) * stride),
        };
      }
      const original = row("original", "original/" + page);
      const removed = row("removed", "gpui/" + page + "-without-" + axis);
      const declared = row("declared", "gpui/" + page);
      const before = measure(original, removed);
      const after = measure(original, declared);
      console.log([w, page, ...before, ...after].join("\t"));
      if (family === "complete") assert.deepEqual(removed.pixels, declared.pixels, page);
      else if (kind === "italic") {
        assert.equal(after[0], 0, page);
        assert(
          after.every((v, i) => v < before[i]),
          page,
        );
      }
    }
  }
}
