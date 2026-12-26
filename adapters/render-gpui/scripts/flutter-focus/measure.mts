// Keep failed comparisons as measurements. Only exact whole-window matches
// on both SDK amounts and the omitted control enter the equivalence replay.
import assert from "node:assert/strict";
import { join } from "node:path";
import { readPng } from "../png.mjs";
import { marks } from "../picture-diff.mjs";
import type { Picture } from "../pixels.mts";
import { compareBoxes, read } from "../metric-lengths/flutter.mts";
import { ready, restored, samePicture, type Report } from "../metric-lengths/proof.mts";
import type { Case } from "./controls.mts";

export function different(a: Picture, b: Picture) {
  assert.deepEqual([a.width, a.height, a.channels], [b.width, b.height, b.channels]);
  assert.equal(a.channels, 4);
  let count = 0,
    gt2 = 0,
    peak = 0;
  for (let i = 0; i < a.pixels.length; i += 4) {
    if (a.pixels[i + 3] !== 255 || b.pixels[i + 3] !== 255)
      throw new Error("expected opaque windows");
    const gap = Math.max(
      Math.abs(a.pixels[i] - b.pixels[i]),
      Math.abs(a.pixels[i + 1] - b.pixels[i + 1]),
      Math.abs(a.pixels[i + 2] - b.pixels[i + 2]),
    );
    if (gap) count++;
    if (gap > 2) gt2++;
    peak = Math.max(peak, gap);
  }
  return { count, gt2, peak };
}
const visible = (a: Picture, b: Picture) =>
  marks(a, b, 24).reduce((n: number, x: number) => n + x, 0);

export function measure(out: string, group: Case, width: number, height: number, scale: number) {
  const [property, given, off, other, id] = group;
  const dir = join(out, width + "x" + height);
  const native = join(dir, "controls");
  const folder = join(dir, given + "-" + property);
  const picture = (base: string, name: string) => join(base, name + "-" + scale + ".png");
  const png = (base: string, name: string) => {
    const image = readPng(picture(base, name));
    assert.deepEqual([image.width, image.height], [width * scale, height * scale]);
    return image;
  };
  const report = (name: string): Report => read(picture(folder, name) + ".json");
  const direct = report("direct");
  for (const [name, scene] of [
    ["direct", given],
    ["changed", other],
    ["omitted", off],
    ["control", off],
  ]) {
    if (property === "scrollbarThickness" && name === "control") continue;
    const row = report(name);
    ready(row);
    compareBoxes(row, native, scene, id);
    assert.deepEqual(row.fontUnits, direct.fontUnits);
    // Thickness changes the scroll child’s available space. The lens and
    // cursor only change paint, so every descendant must stay in place.
    if (property !== "scrollbarThickness") restored(direct, row);
  }
  const supplied = png(native, given),
    absent = png(native, off),
    adjusted = png(native, other);
  const base = png(folder, "direct"),
    removed = png(folder, "omitted"),
    changed = png(folder, "changed");
  if (property !== "scrollbarThickness" && property !== "caretWidth") {
    restored(report("control"), report("omitted"));
    samePicture(png(folder, "control"), removed);
  }
  return {
    property,
    given,
    width,
    height,
    scale,
    direct: different(supplied, base),
    change: different(adjusted, changed),
    omission: different(absent, removed),
    control: property === "scrollbarThickness" ? null : different(absent, png(folder, "control")),
    hostOff: visible(supplied, absent),
    hostChange: visible(supplied, adjusted),
    drawnOff: visible(base, removed),
    drawnChange: visible(base, changed),
  };
}

export type Measurement = ReturnType<typeof measure>;
export function exact(r: Measurement) {
  return (
    [r.direct, r.change, r.omission, r.control].every((v) => v?.count === 0) &&
    [r.hostOff, r.hostChange, r.drawnOff, r.drawnChange].every(
      (n) => Number.isSafeInteger(n) && n > 8,
    )
  );
}
