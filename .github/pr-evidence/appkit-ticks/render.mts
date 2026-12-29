// node render.mts WORKDIR EXPAND_CONTROLS DRAW_MODELS before|after
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { element, type Fact } from "../apple-metrics/inputs.mts";
import { copyTree } from "../../../adapters/render-gpui/scripts/replicator-model.mts";
import { rect, WHITE } from "../../../scripts/platforms/value-cases/given.mjs";
import { readerTree } from "../../../adapters/render-gpui/scripts/value-models.mjs";
import { location } from "../../../adapters/render-gpui/scripts/picture-content.mjs";
import { rewrittenModel } from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";

type Frame = [number, number, number, number];
type Indicator = {
  ticks: number;
  major?: number;
  side?: string;
  frame: Frame;
  min: number;
  max: number;
  value: number;
  style: string;
};
const frame = (box: Frame): Fact => ["QuartzCore.CALayer.frame", rect(...box)];
const fill = (color: number[]): Fact => ["QuartzCore.CALayer.backgroundColor", color];
function indicator(input: Indicator) {
  const path = "AppKit.NSLevelIndicator.";
  const facts: Fact[] = [
    ["AppKit.NSView.frame", rect(...input.frame)],
    [path + "numberOfTickMarks", input.ticks],
  ];
  if (input.major !== undefined) facts.push([path + "numberOfMajorTickMarks", input.major]);
  if (input.side) facts.push([path + "tickMarkPosition", input.side]);
  const node = readerTree(
    {
      view: "NSLevelIndicator",
      facts,
      values: {
        levelIndicatorStyle: input.style,
        minValue: input.min,
        maxValue: input.max,
        doubleValue: input.value,
      },
    },
    "macOS",
  );
  assert.deepEqual(node.unresolvedStyle ?? [], []);
  assert.equal(node.control.variant, "continuous");
  return node;
}
const sha256 = createHash("sha256")
  .update(readFileSync(new URL("reference.swift", import.meta.url)))
  .digest("hex");
const [work, expand, tool, stage] = process.argv.slice(2);
assert.ok(["before", "after"].includes(stage));
const names = [
  "above",
  "one",
  "fraction",
  "below",
  "default",
  "ends",
  "uneven",
  "minor",
  "all",
  "plain",
  "tint",
  "other",
  "omitted",
  "white",
  "mixed",
  "alpha",
  "nested",
  "removed",
  "alternate",
];
for (const [width, height] of [
  [390, 844],
  [1440, 920],
])
  for (const scale of [1, 2]) {
    const dir = join(work, width + "x" + height + "-" + scale);
    const pairs: string[] = [],
      rows: string[] = [];
    for (const key of names) {
      const { inputs } = JSON.parse(readFileSync(join(dir, key + ".json"), "utf8"));
      const root =
        "ticks" in inputs
          ? element("case", [frame([0, 0, width, height]), fill(WHITE)], [indicator(inputs)])
          : copyTree(inputs, width, height);
      const model = {
        schemaVersion: 1,
        extractor: { name: "appkit-ticks", version: "1" },
        files: [{ path: "host", language: "swift", sha256 }],
        components: [{ id: "host#controls", name: "controls", location, root }],
        documentStyle: {
          colorScheme: "light",
          rootFontSize: { value: inputs.rootSize, unit: "px" },
        },
      };
      function draw(name: string, value: unknown) {
        const file = join(dir, stage + "-" + name);
        writeFileSync(file + ".json", JSON.stringify(value));
        pairs.push(file + ".json", file + ".expanded");
        rows.push([file + ".expanded", file + ".png", width, height, scale, 1].join("\t"));
      }
      draw(key, model);
      if (key === "tint" || key === "mixed" || key === "above") {
        const property = key === "above" ? "majorTickMarks=number" : "repeatedCopyColor=color";
        for (const form of key === "tint" ? ["token"] : ["token", "inherit"]) {
          const result = rewrittenModel(model, "style." + property, form, { width, height });
          assert.ok(result);
          draw(key + "-" + form, result.model);
        }
      }
    }
    execFileSync(expand, pairs, { stdio: "inherit" });
    const list = join(dir, "draw.tsv");
    writeFileSync(list, rows.join("\n") + "\n");
    execFileSync(tool, [list], {
      stdio: "inherit",
      env: { ...process.env, DUI_DRAW_FONTS: "adapters/render-gpui/fonts", DUI_DRAW_BOXES: "1" },
    });
  }
