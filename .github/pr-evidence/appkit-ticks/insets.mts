// Renderer-only equivalents of the measured NSLayoutGuide relationships.
// No solved coordinate enters a model.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import { join } from "node:path";
import { createHash } from "node:crypto";
import { location } from "../../../adapters/render-gpui/scripts/picture-content.mjs";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { element } from "../apple-metrics/inputs.mts";
import { BLUE, WHITE, rect } from "../../../scripts/platforms/value-cases/given.mjs";
const sha = (bytes: Buffer) => createHash("sha256").update(bytes).digest("hex");
const sha256 = sha(fs.readFileSync(new URL("insets.swift", import.meta.url)));
const [dir, tool, w, h, s] = process.argv.slice(2);
const [width, height, scale] = [w, h, s].map(Number);
const rows: string[] = [];
const cases: string[] = [];
const load = (key: string) => JSON.parse(fs.readFileSync(join(dir, key + ".json"), "utf8"));
for (const side of ["left", "right", "top", "bottom"])
  for (const variant of ["given", "other", "omitted"]) {
    const key = side + "-" + variant;
    const sample = load(key);
    assert.equal(sample.side, side);
    assert.equal(sample.variant, variant);
    const horizontal = ["left", "right"].includes(side);
    const tile = element("case.0", [
      ["AppKit.NSView.frame", rect(horizontal ? 0 : 24, horizontal ? 24 : 0, 64, 40)],
      ["QuartzCore.CALayer.backgroundColor", BLUE],
    ]);
    tile.style = tile.style.filter((d) => d.property !== (horizontal ? "left" : "top"));
    if (variant !== "omitted") {
      const value = {
        kind: "lengthExpression",
        expression: {
          kind: "sum",
          terms: [
            { kind: "dimension", value: sample.multiplier * 100, unit: "percent" },
            { kind: "dimension", value: sample.constant, unit: "dp" },
          ],
        },
      };
      tile.style.push({
        property: side,
        value,
        from: { syntax: "inline", text: "guide", location },
      });
    }
    const root = element(
      "case",
      [
        ["AppKit.NSView.frame", rect(0, 0, width, height)],
        ["QuartzCore.CALayer.backgroundColor", WHITE],
      ],
      [tile],
    );
    const model = {
      schemaVersion: 1,
      extractor: { name: "guide", version: "1" },
      files: [{ path: "host", language: "swift", sha256 }],
      components: [{ id: "host#guide", name: "guide", location, root }],
      documentStyle: { colorScheme: "light", rootFontSize: { value: sample.rootSize, unit: "px" } },
    };
    const file = join(dir, key);
    fs.writeFileSync(file + ".model", JSON.stringify(model));
    cases.push(key);
    rows.push([file + ".model", file + ".png", width, height, scale, 1].join("\t"));
  }
const list = join(dir, "draw.tsv");
fs.writeFileSync(list, rows.join("\n") + "\n");
execFileSync(tool, [list], {
  stdio: "inherit",
  env: { ...process.env, DUI_DRAW_FONTS: "adapters/render-gpui/fonts", DUI_DRAW_BOXES: "1" },
});
const scores = [];
for (const key of cases) {
  const report = load(key + ".png"),
    sample = load(key);
  assert.deepEqual([report.open, report.unresolved, report.unrenderable], [[], [], []], key);
  const tile = report.boxes.find((b) => b.id === "case.0");
  assert.deepEqual([tile.x, tile.y, tile.width, tile.height], sample.box, key);
  const actual = readPng(join(dir, key + ".png"));
  assert.deepEqual([actual.width, actual.height], [width * scale, height * scale]);
  const sdk = fs.readFileSync(join(dir, key + ".rgba"));
  assert.ok(actual.pixels.equals(sdk), key + " pixels");
  const base = fs.readFileSync(join(dir, sample.side + "-given.rgba"));
  let changes = 0;
  for (let i = 0; i < sdk.length; i += 4)
    if (base.readUInt32LE(i) !== sdk.readUInt32LE(i)) changes++;
  assert.equal(changes > 0, sample.variant !== "given");
  scores.push([width + "x" + height + "-" + scale, key, sample.box, changes, sha(sdk)].join("\t"));
}
fs.writeFileSync(join(dir, "results.tsv"), scores.join("\n") + "\n");
