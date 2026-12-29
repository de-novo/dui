import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import { join } from "node:path";
import { read } from "../../../adapters/render-gpui/scripts/metric-lengths/flutter.mts";
import type { Node, Report } from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { model } from "./inputs.mts";
export function batch(
  tool: string,
  dir: string,
  width: number,
  height: number,
  scale: number,
  source?: string,
) {
  const picture = (key: string) => join(dir, key + ".png");
  const seen = new Set<string>();
  return {
    png: (key: string) => readPng(picture(key)),
    report: (key: string): Report => read(picture(key) + ".json"),
    render(trees: Record<string, Node>) {
      const list = join(dir, "draw.tsv");
      const rows = Object.entries(trees).map(([key, root]) => {
        assert.ok(!seen.has(key));
        seen.add(key);
        const path = join(dir, key + ".model.json");
        fs.writeFileSync(
          path,
          JSON.stringify(
            model(
              root,
              source ?? (key.startsWith("corners-") ? "corners.swift" : "reference.swift"),
            ),
          ),
        );
        return [path, picture(key), width, height, scale, 1].join("\t");
      });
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
    },
  };
}
