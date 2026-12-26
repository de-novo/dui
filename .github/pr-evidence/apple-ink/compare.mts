// Neither the source path nor the captured pixels choose a smoothing mode.
// Compare each of the four existing modes with each measured SDK state.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { inflateRawSync } from "node:zlib";
import { element } from "../apple-metrics/inputs.mts";
import { batch } from "../apple-metrics/batch.mts";
import {
  declare,
  textNode,
  location,
} from "../../../adapters/render-gpui/scripts/picture-content.mjs";
import { dp, rect } from "../../../scripts/platforms/value-cases/given.mjs";
import { ready, type Node } from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
const [dir, tool, w, h, s] = process.argv.slice(2);
const [width, height, scale] = [w, h, s].map(Number);
const draws = batch(tool, dir, width, height, scale, "../apple-ink/Ink.swift");
const family = "Droid Sans Fallback",
  text = "海辺の灯台";
const colors = {
  implicit: [],
  black: ["#000000ff"],
  blue: ["#0060e0ff"],
  half: ["#0060e080"],
  mixed: ["#0060e0ff", "#d72d2eff", "#00a064ff", "#000000ff", "#d72d2e80"],
};
function box(id: string, width: number, height: number, size: number) {
  return element(id, [
    ["AppKit.NSView.frame", rect(0, 0, width, height)],
    ["AppKit.NSControl.font", { familyName: { value: family }, pointSize: dp(size) }],
  ]);
}
const color = (hex: string) => declare("color", { kind: "color", value: hex });
const trees: Record<string, Node> = {};
const scores = [];
const modes = ["auto", "grayscale", "none", "subpixel"];
for (const [base, ground] of [
  ["white", "#ffffffff"],
  ["paper", "#ddbb91ff"],
]) {
  for (const [ink, paint] of Object.entries(colors)) {
    for (const advance of [30, 15]) {
      const name = [w, s, base, ink, advance].join("-");
      for (const mode of modes) {
        const root = box("case", width, height, 18);
        root.style.push(declare("background", { kind: "color", value: ground }));
        const tile = box("case.0", 320, 180, 23);
        root.children.push(tile);
        tile.style.push(
          declare("whiteSpace", { kind: "keyword", value: "pre-wrap" }),
          declare("fixedGlyphAdvance", { kind: "length", ...dp(advance) }),
        );
        if (mode !== "auto")
          tile.style.push(declare("glyphSmoothing", { kind: "keyword", value: mode }));
        if (paint.length < 2) {
          if (paint.length) tile.style.push(color(paint[0]));
          tile.children.push(textNode(text, "case.0.text"));
        } else {
          for (const [i, glyph] of [...text].entries()) {
            const id = "case.0." + i;
            tile.children.push({
              id,
              location,
              kind: "element",
              tag: "span",
              style: [declare("display", { kind: "keyword", value: "inline" }), color(paint[i])],
              children: [textNode(glyph, id + ".text")],
            });
          }
        }
        trees[name + "-" + mode] = root;
      }
    }
  }
}
draws.render(trees);
function diff(a: Buffer, b: Buffer) {
  assert.equal(a.length, width * height * scale * scale * 4);
  assert.equal(a.length, b.length);
  if (a.equals(b)) return 0;
  let count = 0;
  for (let i = 0; i < a.length; i += 4) if (a.readUInt32LE(i) !== b.readUInt32LE(i)) count++;
  return count;
}
for (const key of Object.keys(trees)) {
  const name = key.slice(0, key.lastIndexOf("-"));
  const input = (smooth: boolean) =>
    inflateRawSync(fs.readFileSync(join(dir, name + "-" + smooth + ".deflate")));
  const report = draws.report(key);
  if (key.endsWith("-subpixel")) {
    assert.equal(report.error, undefined);
    assert.deepEqual(report.unresolved, []);
    assert.deepEqual(report.open, []);
    assert.deepEqual(report.unrenderable, [
      {
        property: "glyphSmoothing",
        text: "glyphSmoothing",
        reason:
          "the map viewer draws every card in one GPUI application, whose single text rendering mode stays the platform default",
        unrenderable: true,
      },
    ]);
    scores.push([key, "unrenderable", "-", "-"].join("\t"));
    continue;
  }
  ready(report);
  const lines = report.boxes.find((b) => b.id === "case.0").textLines;
  const width = Number(name.split("-").at(-1)) * text.length;
  const geometry =
    lines.every((line) => line.style.font.family === family && line.baseline === 24) &&
    lines.map((line) => line.text).join("") === text &&
    lines.reduce((n, line) => n + line.width, 0) === width;
  const actual = draws.png(key);
  assert.equal(actual.channels, 4);
  scores.push(
    [
      key,
      geometry ? "equal" : "different",
      diff(input(true), actual.pixels),
      diff(input(false), actual.pixels),
    ].join("\t"),
  );
}
fs.writeFileSync(join(dir, w + "-" + s + ".tsv"), scores.join("\n") + "\n");
