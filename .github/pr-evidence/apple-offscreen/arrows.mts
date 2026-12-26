// Windowless Mac Catalyst can draw an application's own background view.
// Its presentation controller cannot supply placement without presentation.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import { join } from "node:path";
import { declare, location } from "../../../adapters/render-gpui/scripts/picture-content.mjs";
import { readPng, rgbaPixels } from "../../../adapters/render-gpui/scripts/png.mjs";
import { convertElement } from "../../../scripts/platforms/convert.mjs";
import { BLUE, WHITE, rect } from "../../../scripts/platforms/value-cases/given.mjs";
import { ready, effect } from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
import { withoutCell } from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";
const [dir, tool, w, h, s] = process.argv.slice(2);
const [width, height, scale] = [w, h, s].map(Number);
const sha = (bytes: Buffer) => createHash("sha256").update(bytes).digest("hex");
const sha256 = sha(fs.readFileSync(new URL("Arrows.swift", import.meta.url)));
const kinds = ["Width", "Height", "Offset"];
const names = ["given", "other", "omitted"];
const read = (file: string) => JSON.parse(fs.readFileSync(join(dir, file + ".json"), "utf8"));
function view(
  id: string,
  frame: number[],
  color: number[],
  facts: [string, number, string][] = [],
) {
  const { style, unresolvedStyle } = convertElement(
    [["UIView.frame", rect(...frame)], ["UIView.backgroundColor", color], ...facts].map(
      ([path, value, unit]) => ({
        platform: "iOS",
        path: "UIKit." + path,
        value,
        ...(unit ? { unit } : {}),
        direction: "ltr",
        yAxis: "down",
        from: { syntax: "inline", text: "control", location },
      }),
    ),
  );
  assert.deepEqual(unresolvedStyle ?? [], []);
  return { kind: "element", id, tag: "div", style, children: [], location };
}
const cases = new Map();
const rows = [];
for (const kind of kinds)
  for (const variant of names) {
    const key = kind + "-" + variant;
    const { body, base, height: rise, offset } = read(key);
    assert.deepEqual(body, [40, 64, 132, 72]);
    const ask = (which: string) => which !== kind || variant !== "omitted";
    const facts = [];
    if (ask("Width")) facts.push(["UIPopoverBackgroundViewMethods.arrowBase()", base, "dp"]);
    if (ask("Height")) facts.push(["UIPopoverBackgroundViewMethods.arrowHeight()", rise, "dp"]);
    if (kind === "Offset" && ask("Offset"))
      facts.push(["UIPopoverBackgroundView.arrowOffset", offset, "dp"]);
    const tile = view("case.0", body, BLUE, facts);
    tile.style.push(declare("popoverArrowEdge", { kind: "keyword", value: "top" }));
    const root = view("case", [0, 0, width, height], WHITE);
    root.children.push(tile);
    cases.set(key, root);
    const model = {
      schemaVersion: 1,
      extractor: { name: "arrow", version: "1" },
      files: [{ path: "host", language: "swift", sha256 }],
      components: [{ id: "host#arrow", name: "arrow", location, root }],
      documentStyle: { colorScheme: "light", rootFontSize: { value: 18, unit: "px" } },
    };
    const path = join(dir, key);
    fs.writeFileSync(path + ".model", JSON.stringify(model));
    rows.push([path + ".model", path + ".png", width, height, scale, 1].join("\t"));
  }
const list = join(dir, "draw.tsv");
fs.writeFileSync(list, rows.join("\n") + "\n");
execFileSync(tool, [list], {
  stdio: "inherit",
  env: { ...process.env, DUI_DRAW_BOXES: "1", DUI_DRAW_FONT_UNITS: "1" },
});
const images = (key: string) => {
  const image = readPng(join(dir, key + ".png"));
  assert.deepEqual([image.width, image.height], [width * scale, height * scale]);
  return { ...image, channels: 4, pixels: rgbaPixels(image) };
};
const scores = [];
for (const kind of kinds) {
  const cell = "style.popoverArrow" + kind + "=length:dp";
  const omitted = cases.get(kind + "-omitted");
  for (const variant of names) {
    const key = kind + "-" + variant;
    const report = read(key + ".png");
    ready(report);
    assert.deepEqual(
      report.boxes.map((b) => [b.id, b.x, b.y, b.width, b.height]),
      [
        ["case", 0, 0, width, height],
        ["case.0", 40, 64, 132, 72],
      ],
    );
    assert.deepEqual(withoutCell(cases.get(key), cell), omitted);
    const ref = images(key + "-sdk"),
      actual = images(key);
    if (variant !== "given") {
      effect(ref, images(kind + "-given-sdk"));
      effect(actual, images(kind + "-given"));
    }
    let mismatch = 0;
    for (let i = 0; i < ref.pixels.length; i += 4) {
      if (ref.pixels.readUInt32LE(i) === actual.pixels.readUInt32LE(i)) continue;
      assert.ok(i < width * scale * 64 * scale * 4, "body mismatch");
      mismatch++;
    }
    scores.push(
      [width + "x" + height + "-" + scale, key, mismatch, sha(ref.pixels), sha(actual.pixels)].join(
        "\t",
      ),
    );
  }
}
fs.writeFileSync(join(dir, "arrows.tsv"), scores.join("\n") + "\n");
