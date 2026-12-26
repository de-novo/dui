// Measure the original, changed and missing setting independently of UIKit.
// The two direct TextKit inputs test the model only. No macOS reader for
// those two SDK declarations is assumed here.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { element, type Fact } from "../apple-metrics/inputs.mts";
import { batch } from "../apple-metrics/batch.mts";
import { declare, textNode } from "../../../adapters/render-gpui/scripts/picture-content.mjs";
import { BLUE, dp, rect, WHITE } from "../../../scripts/platforms/value-cases/given.mjs";
import { units } from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
const [dir, tool, w, h, s] = process.argv.slice(2);
const [width, height, scale] = [w, h, s].map(Number);
const draws = batch(tool, dir, width, height, scale, "../appkit-ticks/typography.swift");
const variants = ["given", "other", "omitted"];
const cases = ["paragraphSpacingBefore", "fixedGlyphAdvance", "fontLeading"];
const trees: Record<string, Node> = {};
const rows = [];
const font = (family: string, size: number): Fact => [
  "AppKit.NSControl.font",
  { familyName: { value: family }, pointSize: dp(size) },
];
const frame = (w: number, h: number): Fact => ["AppKit.NSView.frame", rect(0, 0, w, h)];
for (const property of cases) {
  const title = property === "fontLeading";
  const keys = title ? ["standard", "tight", "loose", "omitted"] : variants;
  for (const variant of keys) {
    const key = property + "-" + variant;
    const sample = JSON.parse(fs.readFileSync(join(dir, key + ".json"), "utf8"));
    const base = { api: "SwiftUICore.Font.title" };
    const swift =
      variant === "omitted"
        ? base
        : {
            api: "SwiftUICore.Font.leading(_:)",
            args: { self: { value: base }, leading: { value: variant } },
          };
    const tile = element("case.0", [
      frame(320, 180),
      ["AppKit.NSTextField.textColor", BLUE],
      title ? ["SwiftUICore.View.font(_:)", swift] : font(sample.family, sample.pointSize),
    ]);
    tile.style.push(declare("whiteSpace", { kind: "keyword", value: "pre-wrap" }));
    if (!title && variant !== "omitted")
      tile.style.push(declare(property, { kind: "length", ...dp(sample.amount) }));
    tile.children.push(textNode(sample.text, "case.0.text"));
    trees[key] = element(
      "case",
      [
        frame(width, height),
        ["QuartzCore.CALayer.backgroundColor", WHITE],
        font(sample.family ?? "Droid Sans Fallback", 18),
      ],
      [tile],
    );
  }
}
draws.render(trees);
function diff(a: Buffer, b: Buffer) {
  assert.equal(a.length, b.length);
  let count = 0;
  for (let i = 0; i < a.length; i += 4) if (a.readUInt32LE(i) !== b.readUInt32LE(i)) count++;
  return count;
}
const sdk = (key: string) => fs.readFileSync(join(dir, key + ".rgba"));
for (const [key, tree] of Object.entries(trees)) {
  const report = draws.report(key);
  const property = key.split("-")[0];
  const amount = tree.children[0].style.find((d) => d.property === property)?.value;
  const own = report.fontUnits?.["case.0"],
    root = report.fontUnits?.case;
  const metrics =
    own &&
    root &&
    units.every((u) => own[u] > 0 && root[u] > 0) &&
    own.family === root.family &&
    own.size === 23 &&
    root.size === 18;
  const image = draws.png(key);
  const actual = sdk(key);
  const errors = [report.open, report.unresolved, report.unrenderable].flat().length;
  rows.push(
    [
      w + "x" + h + "-" + s,
      key,
      JSON.stringify(amount) ?? "-",
      metrics ? "complete" : "unverified",
      errors,
      diff(actual, sdk(property + "-omitted")),
      diff(actual, image.pixels),
    ].join("\t"),
  );
}
fs.writeFileSync(join(dir, "text.tsv"), rows.join("\n") + "\n");

// Keep these diagnostic round trips separate from the platform ledger.
// The generic length helper takes elements. Restore the identical text
// leaf before drawing or comparing any alternative.
import {
  alternatives,
  effect,
  ready,
  restored,
  samePicture,
  type Node,
} from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
import { withoutCell } from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";
const candidates: Record<string, Node> = {};
const audit = [];
for (const property of ["paragraphSpacingBefore", "fixedGlyphAdvance"]) {
  const omitted = trees[property + "-omitted"];
  for (const variant of ["given", "other"]) {
    const key = property + "-" + variant;
    const tree = structuredClone(trees[key]);
    const report = draws.report(key);
    ready(report);
    assert.deepEqual(withoutCell(tree, "style." + property + "=length:dp"), omitted);
    const leaf = tree.children[0].children.pop();
    assert.equal(leaf.kind, "text");
    assert.deepEqual(tree.children[0].children, []);
    const family = "Droid Sans Fallback";
    const missing = structuredClone(report);
    missing.fontUnits["case.0"] = { unavailable: "missing face" };
    assert.throws(() => alternatives(tree, property, missing, family), /unverified/);
    const wrong = structuredClone(report);
    wrong.fontUnits["case.0"].ric += 1;
    assert.throws(() => alternatives(tree, property, wrong, family), /wrong root/);
    for (const { tree: alternative, unit, cell, basis, value } of alternatives(
      tree,
      property,
      report,
      family,
    )) {
      const name = key + "-" + unit;
      alternative.children[0].children.push(leaf);
      assert.deepEqual(withoutCell(alternative, cell), omitted);
      candidates[name] = alternative;
      audit.push({ name, key, basis, value });
    }
  }
  for (const change of ["other", "omitted"]) {
    const original = draws.png(property + "-given");
    const control = draws.png(property + "-" + change);
    effect(original, control);
    effect(
      { ...original, pixels: sdk(property + "-given") },
      { ...control, pixels: sdk(property + "-" + change) },
    );
  }
}
draws.render(candidates);
const diagnostic = audit.map(({ key, name, basis, value }) => {
  const original = draws.png(key);
  const alternate = draws.png(name);
  const changed = diff(original.pixels, alternate.pixels);
  const unequal = diff(sdk(key), alternate.pixels);
  const report = draws.report(name);
  let outcome = "restored";
  try {
    restored(draws.report(key), report);
    samePicture(original, alternate);
  } catch (error) {
    if (!(error instanceof assert.AssertionError)) throw error;
    outcome = "different";
  }
  return [w + "x" + h + "-" + s, name, basis, value, outcome, changed, unequal].join("\t");
});
fs.writeFileSync(join(dir, "metrics.tsv"), diagnostic.join("\n") + "\n");
