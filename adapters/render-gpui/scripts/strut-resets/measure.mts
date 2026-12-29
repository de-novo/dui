// Read actual line fragments from DUI_DRAW_BOXES. inkOffset is the difference
// between the metric baseline and the row chosen for painting a glyph.
import assert from "node:assert/strict";
import { join } from "node:path";
import { readPng } from "../png.mjs";
import { marks } from "../picture-diff.mjs";
import { samePicture } from "../metric-lengths/proof.mts";
import type { Picture } from "../pixels.mts";
import { names, read, sizes, type Probe } from "./models.mts";

type Fragment = {
  text: string;
  width: number;
  height: number;
  baseline: number;
  style: { font: { glyphs?: { inkOffset?: number } } };
};
type Box = {
  id: string;
  x: number;
  y: number;
  width: number;
  height: number;
  textLines?: Fragment[];
};
type Line = { baseline: number; height: number; width: number };
type Geometry = { rect: number[]; lines: Line[] };

export function geometry(report: {
  boxes: Box[];
  open: unknown[];
  unrenderable: unknown[];
  unresolved: unknown[];
  error?: string;
}) {
  assert.equal(report.error, undefined);
  for (const gaps of [report.open, report.unresolved, report.unrenderable])
    assert.deepEqual(gaps, []);
  const root = report.boxes.find((b) => b.id === "case.0");
  assert.ok(root);
  const lines = report.boxes.flatMap((b) =>
    (b.textLines ?? [])
      .filter((f) => f.text.trim())
      .map((f) => ({
        text: f.text,
        width: f.width,
        height: f.height,
        baseline: b.y - root.y + f.baseline - (f.style.font.glyphs?.inkOffset ?? 0),
        origin: b.y - root.y + f.baseline,
      })),
  );
  assert.deepEqual(
    lines.map((l) => l.text),
    ["xxxx", "xxx", "xx"],
  );
  return { rect: [root.x, root.y, root.width, root.height], lines };
}

export function delta(sdk: Geometry, dui: Geometry) {
  assert.equal(sdk.lines.length, 3);
  assert.equal(dui.lines.length, 3);
  assert.equal(sdk.rect.length, 4);
  assert.equal(dui.rect.length, 4);
  const close = (a: number, b: number) => Math.abs(a - b) < 0.001;
  const count = (key: keyof Line) =>
    sdk.lines.filter((l, i) => close(l[key], dui.lines[i][key])).length;
  return {
    rect: sdk.rect.every((v, i) => close(v, dui.rect[i])),
    baseline: count("baseline"),
    // Flutter LineMetrics.height can keep the text run's own height.
    // A forced strut advances by the difference of successive baselines.
    height: count("height"),
    advances: [1, 2].filter((i) =>
      close(
        sdk.lines[i].baseline - sdk.lines[i - 1].baseline,
        dui.lines[i].baseline - dui.lines[i - 1].baseline,
      ),
    ).length,
    width: count("width"),
  };
}

export function pixels(a: Picture, b: Picture) {
  assert.deepEqual([a.width, a.height, a.channels], [b.width, b.height, b.channels]);
  assert.equal(a.channels, 4);
  let gt2 = 0,
    changed = 0,
    peak = 0;
  for (let i = 0; i < a.pixels.length; i += 4) {
    if (a.pixels[i + 3] !== 255 || b.pixels[i + 3] !== 255)
      throw new Error("unexpected transparency");
    const gap = Math.max(
      Math.abs(a.pixels[i] - b.pixels[i]),
      Math.abs(a.pixels[i + 1] - b.pixels[i + 1]),
      Math.abs(a.pixels[i + 2] - b.pixels[i + 2]),
    );
    if (gap > 0) changed++;
    if (gap > 2) gt2++;
    peak = Math.max(peak, gap);
  }
  const visible = marks(a, b, 24).reduce((s: number, v: number) => s + v, 0);
  return { changed, gt2, peak, visible };
}

function measure(dir: string, probe: Probe, scale: number, w: number, h: number) {
  const path = (side: string, phase: string) => join(dir, side, probe + "-" + phase);
  const host = (phase: string) => read(path("native", phase) + ".json");
  const png = (side: string, phase: string) => path(side, phase) + "-" + scale + ".png";
  const loaded = new Map<string, Picture>();
  function load(file: string) {
    const cached = loaded.get(file);
    if (cached) return cached;
    const image = readPng(file);
    assert.deepEqual([image.width, image.height, image.channels], [w * scale, h * scale, 4]);
    loaded.set(file, image);
    return image;
  }
  const native = (phase: string) => load(png("native", phase));
  const drawn = (phase: string) => load(png("dui", phase));
  const metrics = (phase: string) => geometry(read(png("dui", phase) + ".json"));
  const pair = (phase: string, model = phase) => ({
    ...delta(host(phase), metrics(model)),
    ...pixels(native(phase), drawn(model)),
  });
  const before = metrics("before"),
    given = metrics("given"),
    omitted = metrics("omitted");
  samePicture(native("before"), native("restored"));
  assert.deepEqual(host("given").tree, host("cold").tree);
  return {
    probe,
    scale,
    before,
    given,
    omitted,
    control: pair("before"),
    set: pair("given"),
    fresh: pair("cold", "given"),
    sdkChange: pixels(native("before"), native("given")),
    sdkColdChange: pixels(native("before"), native("cold")),
    sdkAbsent: pixels(native("absent"), native("given")),
    // SDK field omission can trigger a registered default. Removing the
    // resulting model property is an independent negative control.
    absentVsOmitted: pair("absent", "omitted"),
    directChange: pixels(drawn("omitted"), drawn("given")),
    orderedChange: pixels(drawn("removed"), drawn("ordered")),
    precedence: pixels(drawn("ordered"), drawn("given")),
    reset: pixels(drawn("removed"), drawn("before")),
    fallback: pixels(drawn("omitted"), drawn("before")),
    ordered: metrics("ordered"),
    removed: metrics("removed"),
  };
}
export function scores(out: string) {
  return sizes.flatMap(([w, h]) =>
    names.flatMap((probe) =>
      [1, 2].map((scale) => ({ w, h, ...measure(join(out, w + "x" + h), probe, scale, w, h) })),
    ),
  );
}
