// The TextKit properties are model-level diagnostics, separate from reader coverage.
import assert from "node:assert/strict";
import fs from "node:fs";
import { inflateRawSync } from "node:zlib";
import { join } from "node:path";
import { element, type Fact } from "../apple-metrics/inputs.mts";
import { batch } from "../apple-metrics/batch.mts";
import { declare, textNode } from "../../../adapters/render-gpui/scripts/picture-content.mjs";
import { BLUE, dp, rect, WHITE } from "../../../scripts/platforms/value-cases/given.mjs";
import {
  units,
  effect,
  ready,
  alternatives,
  restored,
  samePicture,
  type Node,
} from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
import { withoutCell } from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";

import { convertElement } from "../../../scripts/platforms/convert.mjs";
import { location } from "../../../adapters/render-gpui/scripts/picture-content.mjs";
const [dir, tool, w, h, s, host] = process.argv.slice(2);
const [width, height, scale] = [w, h, s].map(Number);
const draws = batch(tool, dir, width, height, scale, "../apple-offscreen/Type.swift");
const trees: Record<string, Node> = {};
const read = (key: string) => JSON.parse(fs.readFileSync(join(dir, key + ".json"), "utf8"));
const raw = (key: string) => inflateRawSync(fs.readFileSync(join(dir, key + ".deflate")));
const family = "Droid Sans Fallback";
const font = (size: number): Fact => [
  "AppKit.NSControl.font",
  { familyName: { value: family }, pointSize: dp(size) },
];
const frame = (width: number, height: number): Fact => [
  "AppKit.NSView.frame",
  rect(0, 0, width, height),
];
const keyword = (name: string, value: string) => declare(name, { kind: "keyword", value });
const samples = fs
  .readdirSync(dir)
  .filter((n) => n.endsWith(".deflate"))
  .map((n) => n.slice(0, -8))
  .sort();
const catalyst = host === "catalyst";
assert.equal(samples.length, catalyst ? 24 : 25);
function metric(property: string, variant: string, amount: number) {
  if (variant === "omitted" || variant === "standard") return [];
  if (!catalyst)
    return [
      property === "fontLeading"
        ? keyword(property, variant)
        : declare(property, { kind: "length", ...dp(amount) }),
    ];
  const path =
    property === "fontLeading"
      ? "UIFontDescriptor.SymbolicTraits." +
        (variant === "tight" ? "traitTightLeading" : "traitLooseLeading")
      : property === "paragraphSpacingBefore"
        ? "NSParagraphStyle.paragraphSpacingBefore"
        : "UIFontDescriptor.AttributeName.fixedAdvance";
  const { style, unresolvedStyle } = convertElement([
    {
      platform: "iOS",
      path: "UIKit." + path,
      ...(property === "fontLeading" ? { value: true } : { value: amount, unit: "dp" }),
      direction: "ltr",
      yAxis: "down",
      from: { syntax: "inline", text: "host", location },
    },
  ]);
  assert.deepEqual(unresolvedStyle ?? [], []);
  assert.deepEqual(
    style.map((d) => d.property),
    [property],
  );
  return style;
}
for (const key of samples) {
  const [color, property, variant] = key.split("-");
  const { inputs } = read(key);
  assert.equal(inputs.family, family);
  assert.deepEqual([inputs.rootSize, inputs.size, inputs.color], [18, 23, color]);
  const ink = color === "blue" ? BLUE : [0, 0, 0, 255];
  const tile = element("case.0", [
    frame(320, 180),
    ...(color === "default" ? [] : [["AppKit.NSTextField.textColor", ink] as Fact]),
    font(inputs.size),
  ]);
  tile.style.push(keyword("whiteSpace", "pre-wrap"));
  tile.style.push(...metric(property, variant, inputs.amount));
  tile.children.push(textNode(inputs.text, "case.0.text"));
  trees[key] = element(
    "case",
    [frame(width, height), ["QuartzCore.CALayer.backgroundColor", WHITE], font(inputs.rootSize)],
    [tile],
  );
}
draws.render(trees);
function diff(a: Buffer, b: Buffer) {
  assert.equal(a.length, width * height * scale * scale * 4);
  assert.equal(a.length, b.length);
  let count = 0;
  for (let i = 0; i < a.length; i += 4) if (a.readUInt32LE(i) !== b.readUInt32LE(i)) count++;
  return count;
}
const results = [],
  positions = [];
for (const [key, tree] of Object.entries(trees)) {
  const [color, prop, variant] = key.split("-");
  const report = draws.report(key);
  ready(report);
  for (const [id, size] of [
    ["case", 18],
    ["case.0", 23],
  ] as const) {
    const face = report.fontUnits[id];
    assert.equal(face.family, family);
    assert.equal(face.size, size);
    assert.ok(units.every((u) => face[u] > 0));
  }
  const { inputs, positions: glyphs, postscript } = read(key);
  const { textLines } = report.boxes.find((b) => b.id === "case.0");
  // The GPUI report exposes line geometry. Never infer glyph positions
  // by dividing that width, even when a particular face is monospaced.
  const lines = textLines.map((line) => {
    assert.equal(line.style.font.family, inputs.family);
    return [line.x, line.baseline, line.y, line.width, line.height].map((p) => p * scale);
  });
  const native = glyphs?.filter((glyph, i) => !i || glyph[1] !== glyphs[i - 1][1]);
  if (glyphs) assert.equal(postscript, "DroidSansFallback");
  const status = !native
    ? "unmeasured"
    : JSON.stringify(native) === JSON.stringify(lines)
      ? "equal"
      : "different";
  positions.push(
    [host, w + "x" + h + "-" + s, key, JSON.stringify(glyphs) ?? "-", JSON.stringify(lines)].join(
      "\t",
    ),
  );
  const omitted = color + "-" + prop + "-omitted";
  if (prop !== "fontLeading")
    assert.deepEqual(withoutCell(tree, "style." + prop + "=length:dp"), trees[omitted]);
  const actual = draws.png(key);
  const ref = raw(key);
  const without = draws.png(omitted);
  results.push(
    [
      host,
      w + "x" + h + "-" + s,
      key,
      status,
      diff(ref, raw(omitted)),
      diff(actual.pixels, without.pixels),
      diff(ref, actual.pixels),
    ].join("\t"),
  );
}
for (const [name, rows] of Object.entries({ positions, results }))
  fs.writeFileSync(join(dir, name + ".tsv"), rows.join("\n") + "\n");
// The two black controls with distinct, non-overlapping advances and the
// spacing controls go through the entire metric replay. Keep both the
// overlapping control and its omission in the primary report above.
if (catalyst) {
  const trials: Record<string, Node> = {};
  const list = [];
  for (const [prop, first] of [
    ["fixedGlyphAdvance", "separated"],
    ["paragraphSpacingBefore", "given"],
  ]) {
    const prefix = "black-" + prop + "-";
    for (const variant of ["other", "omitted"]) {
      const a = prefix + first,
        b = prefix + variant;
      const given = draws.png(a),
        changed = draws.png(b);
      effect(given, changed);
      effect({ ...given, pixels: raw(a) }, { ...changed, pixels: raw(b) });
    }
    for (const variant of [first, "other"]) {
      const key = prefix + variant;
      const tree = structuredClone(trees[key]);
      const leaf = tree.children[0].children.pop();
      assert.equal(leaf.kind, "text");
      assert.equal(tree.children[0].children.length, 0);
      for (const trial of alternatives(tree, prop, draws.report(key), family)) {
        const name = key + "-" + trial.unit;
        trial.tree.children[0].children.push(leaf);
        assert.deepEqual(withoutCell(trial.tree, trial.cell), trees[prefix + "omitted"]);
        trials[name] = trial.tree;
        list.push({ name, key, basis: trial.basis, amount: trial.value });
      }
    }
  }
  draws.render(trials);
  const audit = [];
  for (const { name, key, basis, amount } of list) {
    const original = draws.png(key),
      other = draws.png(name);
    const report = draws.report(name);
    ready(report);
    let geometry = "equal",
      pixels = "equal";
    try {
      restored(draws.report(key), report);
    } catch (err) {
      if (!(err instanceof assert.AssertionError)) throw err;
      geometry = "different";
    }
    try {
      samePicture(original, other);
    } catch (err) {
      if (!(err instanceof assert.AssertionError)) throw err;
      pixels = "different";
    }
    audit.push(
      [
        w + "x" + h + "-" + s,
        name,
        basis,
        amount,
        geometry,
        pixels,
        diff(raw(key), other.pixels),
      ].join("\t"),
    );
  }
  fs.writeFileSync(join(dir, "metrics.tsv"), audit.join("\n") + "\n");
}
