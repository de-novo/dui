import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
export const sizes = [
  [390, 844],
  [1440, 920],
];
export const sides = ["source", "chrome", "dui"];
export const phases = ["absent", "present", "wrong", "removed", "restored"];
export const inputs = [
  "-webkit-mask-position-x",
  "-webkit-mask-position-y",
  "-webkit-perspective-origin-x",
  "-webkit-perspective-origin-y",
  "view-transition-name",
];

export function records(out, log, marker) {
  return fs
    .readFileSync(join(out, log), "utf8")
    .split("\n")
    .flatMap((line) => {
      const at = line.indexOf(marker + " {");
      return at < 0 ? [] : [JSON.parse(line.slice(at + marker.length + 1))];
    });
}

export function picture(out, w, input, phase, side) {
  const stem = input + "-" + phase;
  return side === "source"
    ? join(out, w + "-" + stem + ".png")
    : join(out, "gpui-" + w, side, stem + ".json.png");
}

// Count a pixel once, even if more than one channel differs. Ignore alpha.
export function differences(a, b, width = a.width, height = a.height) {
  assert.equal(a.width, b.width);
  assert.equal(a.height, b.height);
  assert.ok(width <= a.width && height <= a.height);
  let rgb = 0,
    gt2 = 0;
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const pos = y * a.width + x;
      const i = pos * a.channels,
        j = pos * b.channels;
      const delta = Math.max(
        Math.abs(a.pixels[i] - b.pixels[j]),
        Math.abs(a.pixels[i + 1] - b.pixels[j + 1]),
        Math.abs(a.pixels[i + 2] - b.pixels[j + 2]),
      );
      if (delta) rgb++;
      if (delta > 2) gt2++;
    }
  }
  return { rgb, gt2 };
}
