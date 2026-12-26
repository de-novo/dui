// Only the declared inputs cross into the model. Compare all the pixels and
// measured line geometry after drawing, including the omission redraw.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { inflateRawSync } from "node:zlib";
import { createHash } from "node:crypto";
import { batch } from "../apple-metrics/batch.mts";
import { convertElement } from "../../../scripts/platforms/convert.mjs";
import { dp, rect, WHITE } from "../../../scripts/platforms/value-cases/given.mjs";
import {
  location,
  declare,
  textNode,
} from "../../../adapters/render-gpui/scripts/picture-content.mjs";
import { withoutCell } from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";
import { readPng, writePng } from "../../../adapters/render-gpui/scripts/png.mjs";
import {
  sizes,
  wrongFace,
  family,
} from "../../../adapters/render-gpui/scripts/metric-lengths/flutter.mts";
import {
  ready,
  alternatives,
  samePicture,
  restored,
  effect,
  type Node,
  type Report,
} from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
import {
  summarize,
  eligible,
  type Score,
} from "../../../adapters/render-gpui/scripts/metric-lengths/ledger.mts";

const [tool, out, mode] = process.argv.slice(2);
const capture = mode === "capture";
const archive = join(capture ? out : import.meta.dirname, "captures");
const properties = { fixedGlyphAdvance: 24, paragraphSpacingBefore: 10 };
const groups = Object.entries(properties).map(([property, value]) => ({
  picture: property,
  controls: { [property]: value },
}));
const rows: Score[] = [];
const samples = capture ? {} : JSON.parse(fs.readFileSync(join(archive, "samples.json"), "utf8"));
if (capture) fs.mkdirSync(archive, { recursive: true });
const results = ["viewport\tscene\tdifferentPixels\tsdkRGBA\tgpuiRGBA"];
const fractions = ["viewport\tunit\tdirectWidth\trestoredWidth\tgeometry"];
const scores = ["viewport\tproperty\tunit\tbasis\tvalue\talternate\tomissionMarks\talternateMarks"];
type Inputs = {
  text: string;
  family: string;
  size: number;
  rootSize: number;
  color: string;
  amount?: number;
};
type Fact = [string, unknown, string?];
const font = (size: number): Fact => [
  "UILabel.font",
  { familyName: { value: family }, pointSize: dp(size) },
];
function element(id: string, w: number, h: number, inputs: Fact[], children: Node[]) {
  const facts: Fact[] = [["UIView.frame", rect(0, 0, w, h)], ...inputs];
  const { style, unresolvedStyle } = convertElement(
    facts.map(([path, value, unit]) => ({
      platform: "iOS",
      path: "UIKit." + path,
      value,
      ...(unit ? { unit } : {}),
      direction: "ltr",
      yAxis: "down",
      from: { syntax: "inline", text: "host", location },
    })),
  );
  assert.deepEqual(unresolvedStyle ?? [], []);
  return { id, kind: "element", tag: "div", location, style, children };
}
function tree(w: number, h: number, property: string, input: Inputs, label = false) {
  assert.deepEqual([input.family, input.size, input.rootSize], [family, 23, 18]);
  const facts: Fact[] = [
    ...(label ? [font(input.size)] : []),
    ["UILabel.textColor", input.color === "black" ? [0, 0, 0, 255] : [0, 96, 224, 255]],
  ];
  if (input.amount !== undefined)
    facts.push([
      property === "fixedGlyphAdvance"
        ? "UIFontDescriptor.AttributeName.fixedAdvance"
        : "NSParagraphStyle.paragraphSpacingBefore",
      input.amount,
      "dp",
    ]);
  const tile = element("case.0", 320, 180, facts, [textNode(input.text, "case.0.text")]);
  tile.style.push(declare("whiteSpace", { kind: "keyword", value: "pre-wrap" }));
  const root = element("case", w, h, [["UIView.backgroundColor", WHITE]], [tile]);
  // An attributed string has its own explicit face and size. UILabel has additional defaults.
  function attributed(node: Node, size: number) {
    node.style.push(
      declare("fontFamily", { kind: "keyword", value: input.family }),
      declare("fontSize", { kind: "length", ...dp(size) }),
    );
  }
  attributed(root, input.rootSize);
  if (!label) attributed(tile, input.size);
  return root;
}
// The generic unit helper traverses element-only trees. Return the same
// single leaf to every variant before comparing, removing or drawing.
function variants(root: Node, property: string, report: Report) {
  const copy = structuredClone(root);
  const [leaf] = copy.children[0].children.splice(0, 1);
  assert.equal(leaf.kind, "text");
  assert.equal(copy.children[0].children.length, 0);
  const trials = alternatives(copy, property, report, family);
  for (const trial of trials) trial.tree.children[0].children.push(leaf);
  return trials;
}
const hash = (b: Uint8Array) => createHash("sha256").update(b).digest("hex");
function check(width: number, height: number, scale: number) {
  const view = width + "x" + height + "-" + scale,
    dir = join(out, view);
  fs.mkdirSync(dir, { recursive: true });
  const draw = batch(tool, dir, width, height, scale, "../apple-text-metrics/Text.swift");
  const trees: Record<string, Node> = {};
  const controls = Object.keys(properties).flatMap((p) => [
    "black-" + p + "-given",
    "black-" + p + "-other",
    "black-" + p + "-omitted",
    "blue-" + p + "-omitted",
  ]);
  controls.push("black-fixedGlyphAdvance-overlap", "black-fixedGlyphAdvance-fractional");
  for (const key of controls) {
    const id = view + "-" + key;
    if (capture) {
      samples[id] = JSON.parse(fs.readFileSync(join(dir, key + ".json"), "utf8"));
      const bytes = inflateRawSync(fs.readFileSync(join(dir, key + ".deflate")));
      assert.equal(bytes.length, width * height * scale * scale * 4);
      writePng(join(archive, id + ".png"), width * scale, height * scale, bytes);
    }
    const [color, prop, variant] = key.split("-");
    const expected = properties[prop];
    const sample = samples[id];
    assert.equal(sample.postscript, "DroidSansFallback");
    assert.equal(sample.inputs.color, color);
    assert.equal(
      sample.inputs.amount,
      { given: expected, other: expected * 2, overlap: 15, fractional: 30 }[variant],
    );
    trees[key] = tree(width, height, prop, sample.inputs);
  }
  for (const prop of Object.keys(properties)) {
    const prefix = "black-" + prop + "-",
      base = trees[prefix + "given"],
      cell = "style." + prop + "=length:dp";
    for (const v of ["given", "other"])
      assert.deepEqual(withoutCell(trees[prefix + v], cell), trees[prefix + "omitted"]);
    trees[prefix + "label"] = tree(
      width,
      height,
      prop,
      samples[view + "-" + prefix + "given"].inputs,
      true,
    );
    trees[prefix + "remove"] = withoutCell(base, cell);
    trees[prefix + "missing"] = wrongFace(base, "Absent metric proof face");
    trees[prefix + "latin"] = wrongFace(base, "Roboto Mono");
  }
  draw.render(trees);
  for (const key of controls) {
    const id = view + "-" + key,
      report = draw.report(key),
      sample = samples[id];
    ready(report);
    assert.deepEqual(
      report.boxes.map((b) => [b.id, b.x, b.y, b.width, b.height]),
      [
        ["case", ...sample.canvas],
        ["case.0", ...sample.frame],
      ],
    );
    const lines = report.boxes[1].textLines;
    assert.equal(lines.map((l) => l.text).join("\n"), sample.inputs.text);
    assert.deepEqual(
      lines.map((l) => [l.x, l.baseline, l.y, l.width, l.height].map((n) => n * scale)),
      sample.positions.filter((g, i, a) => i === 0 || g[1] !== a[i - 1][1]),
    );
    assert.ok(lines.every((l) => l.style.font.family === family && l.style.font.size === 23));
    const sdk = readPng(join(archive, id + ".png")),
      actual = draw.png(key);
    assert.deepEqual([actual.width, actual.height], [width * scale, height * scale]);
    assert.deepEqual([sdk.width, sdk.height, sdk.channels], [actual.width, actual.height, 4]);
    let count = 0;
    for (let i = 0; i < sdk.pixels.length; i += 4)
      if (sdk.pixels.readUInt32LE(i) !== actual.pixels.readUInt32LE(i)) count++;
    if (key.startsWith("blue") || key.endsWith("overlap")) assert.ok(count > 0);
    else samePicture(sdk, actual);
    results.push([view, key, count, hash(sdk.pixels), hash(actual.pixels)].join("\t"));
  }
  for (const [property, amount] of Object.entries(properties)) {
    const prefix = "black-" + property + "-",
      base = prefix + "given",
      other = prefix + "other",
      omit = prefix + "omitted";
    const report = draw.report(base);
    for (const [key, reason] of [
      ["missing", "missing face"],
      ["latin", "missing metric glyph"],
    ]) {
      const bad = draw.report(prefix + key);
      ready(bad);
      assert.equal(bad.fontUnits["case.0"].unavailable, reason);
      assert.throws(() => variants(trees[base], property, bad), /unverified face or glyphs/);
    }
    const label = prefix + "label";
    ready(draw.report(label));
    assert.throws(
      () => variants(trees[label], property, draw.report(label)),
      /requires plain horizontal text/,
    );
    const wrong = structuredClone(report);
    wrong.fontUnits["case.0"].ric += 1;
    assert.throws(() => variants(trees[base], property, wrong), /wrong root/);
    restored(draw.report(omit), draw.report(prefix + "remove"));
    samePicture(draw.png(omit), draw.png(prefix + "remove"));
    for (const k of [other, omit]) {
      assert.notDeepEqual(report.boxes, draw.report(k).boxes);
      assert.deepEqual(report.fontUnits, draw.report(k).fontUnits);
    }
    const omission = effect(draw.png(base), draw.png(omit)),
      difference = effect(draw.png(base), draw.png(other));
    const keys = [base, other];
    if (property === "fixedGlyphAdvance") keys.push(prefix + "fractional");
    const trials = keys.map((k) => variants(trees[k], property, draw.report(k)));
    const changed = {};
    for (const [i, list] of trials.entries())
      for (const t of list) {
        assert.deepEqual(withoutCell(t.tree, t.cell), trees[omit]);
        changed[keys[i] + "-" + t.unit] = t.tree;
      }
    draw.render(changed);
    const failures = [];
    for (const [i, trial] of trials[0].entries()) {
      for (const key of keys) {
        const k = key + "-" + trial.unit;
        samePicture(draw.png(key), draw.png(k));
        const actual = draw.report(k);
        ready(actual);
        if (key.endsWith("fractional")) {
          const direct = draw.report(key).texts[0].width,
            changed = actual.texts[0].width;
          fractions.push(
            [view, trial.unit, direct, changed, direct === changed ? "equal" : "different"].join(
              "\t",
            ),
          );
        }
        if (key.endsWith("fractional") && ["cap", "ic", "rex", "rcap"].includes(trial.unit)) {
          assert.throws(() => restored(draw.report(key), actual), assert.AssertionError);
          assert.notEqual(actual.texts[0].width, draw.report(key).texts[0].width);
          failures.push(trial.unit);
        } else restored(draw.report(key), actual);
      }
      const { unit, basis, value, cell } = trial,
        alternate = trials[1][i];
      assert.deepEqual(
        [value, alternate.unit, alternate.basis, alternate.value],
        [amount / basis, unit, basis, (2 * amount) / basis],
      );
      scores.push(
        [view, property, unit, basis, value, alternate.value, omission, difference].join("\t"),
      );
      rows.push({
        width,
        height,
        scale,
        cell,
        basis,
        value,
        changed: alternate.value,
        omission,
        difference,
        finding: "same picture as the proven " + property + " (light) with " + amount + " dp",
      });
    }
    const draws = join(out, "draws");
    fs.mkdirSync(draws, { recursive: true });
    for (const picture of [omit, base + "-ic", other + "-ric"])
      fs.copyFileSync(join(dir, picture + ".png"), join(draws, view + "-" + picture + ".png"));
    console.log(view, property, "ten units restored twice, fractional failures", failures);
  }
}
for (const [w, h] of sizes) for (const scale of [1, 2]) check(w, h, scale);
const findings = summarize(rows, groups, "light");
eligible(findings, groups);
assert.throws(() => summarize(rows.slice(1), groups, "light"), /incomplete/);
assert.throws(() => summarize([...rows, rows[0]], groups, "light"), /duplicate/);
assert.throws(() => eligible({}, groups), /incomplete/);
for (const change of [
  { difference: 8 },
  { omission: 0 },
  { changed: rows[0].value },
  { basis: 0 },
]) {
  assert.throws(
    () => summarize([{ ...rows[0], ...change }, ...rows.slice(1)], groups, "light"),
    assert.AssertionError,
  );
}
assert.equal(Object.keys(samples).length, 40);
assert.equal(fractions.length, 41);
assert.equal(rows.length, 80);
if (capture)
  fs.writeFileSync(
    join(archive, "samples.json"),
    "{\n" +
      Object.entries(samples)
        .map(([k, v]) => "  " + JSON.stringify(k) + ": " + JSON.stringify(v))
        .join(",\n") +
      "\n}" +
      "\n",
  );
fs.writeFileSync(join(out, "images.tsv"), results.join("\n") + "\n");
for (const [file, lines] of Object.entries({ scores, fractions }))
  fs.writeFileSync(join(out, file + ".tsv"), lines.join("\n") + "\n");
fs.writeFileSync(join(out, "findings.json"), JSON.stringify(findings, null, 2) + "\n");
