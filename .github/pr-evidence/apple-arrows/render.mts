import fs from "node:fs";
import { join } from "node:path";
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { location } from "../../../adapters/render-gpui/scripts/picture-content.mjs";
import type { Node } from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";

const sha256 = createHash("sha256")
  .update(fs.readFileSync(new URL("Arrows.swift", import.meta.url)))
  .digest("hex");
export function model(root: Node) {
  return {
    schemaVersion: 1,
    extractor: { name: "apple-arrows", version: "1" },
    files: [{ path: "host", language: "swift", sha256 }],
    components: [{ id: "host#arrow", name: "arrow", location, root }],
    documentStyle: { rootFontSize: { value: 18, unit: "px" }, colorScheme: "light" },
  };
}
type Model = ReturnType<typeof model>;

export function render(
  tool: string,
  dir: string,
  models: Map<string, Model>,
  width: number,
  height: number,
  scale: number,
) {
  const rows = [];
  for (const [key, input] of models) {
    const file = join(dir, key);
    fs.writeFileSync(file + ".model", JSON.stringify(input));
    rows.push([file + ".model", file + ".png", width, height, scale, 1].join("\t"));
  }
  const list = join(dir, "draw.tsv");
  fs.writeFileSync(list, rows.join("\n") + "\n");
  execFileSync(tool, [list], {
    stdio: "inherit",
    env: {
      ...process.env,
      DUI_DRAW_FONTS: "adapters/render-gpui/fonts",
      DUI_DRAW_BOXES: "1",
      DUI_DRAW_FONT_UNITS: "1",
    },
  });
}
