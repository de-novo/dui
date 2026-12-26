import assert from "node:assert/strict";
import { declare, location } from "../../../adapters/render-gpui/scripts/picture-content.mjs";
import { family } from "../../../adapters/render-gpui/scripts/metric-lengths/flutter.mts";
import type { Node } from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
import { withoutCell } from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";
export const modes = [
  "omitted",
  "normal",
  "source",
  "clear",
  "source-in",
  "source-out",
  "source-atop",
  "destination-in",
  "destination-out",
  "destination-over",
  "destination-atop",
  "xor",
  "plus",
  "plus-darker",
];
function rectangle(
  id: string,
  x: number,
  y: number,
  w: number,
  h: number,
  ink?: string,
  children: Node[] = [],
): Node & { tag: string } {
  const length = (name: string, value: number) =>
    declare(name, { kind: "length", value, unit: "dp" });
  const style = [length("width", w), length("height", h)];
  if (id === "case")
    style.push(length("fontSize", 18), declare("fontFamily", { kind: "keyword", value: family }));
  else
    style.push(
      declare("position", { kind: "keyword", value: "absolute" }),
      length("left", x),
      length("top", y),
    );
  if (ink) style.push(declare("background", { kind: "color", value: "#" + ink + "ff" }));
  return { id, tag: "div", kind: "element", style, children, location };
}
export function layers(w: number, h: number) {
  const trees: Record<string, Node> = {};
  for (const mode of modes) {
    const source = rectangle("source", 44, 24, 100, 80, undefined, [
      rectangle("orange", 8, 8, 56, 40, "e14b19"),
      rectangle("pink", 40, 24, 56, 48, "af1996"),
    ]);
    if (mode !== "omitted")
      source.style.push(declare("blendMode", { kind: "keyword", value: mode }));
    const group = rectangle("group", 20, 20, 160, 120, undefined, [
      rectangle("blue", 12, 16, 80, 72, "197de1"),
      rectangle("green", 60, 36, 56, 40, "32af4b"),
      source,
      rectangle("last", 16, 64, 130, 4, "000000"),
    ]);
    group.style.push(declare("opacity", { kind: "number", value: 0.8 }));
    const root = rectangle("case", 0, 0, w, h, "ffffff", [group]);
    if (mode !== "omitted")
      assert.deepEqual(withoutCell(root, "style.blendMode=" + mode), trees.omitted);
    trees[mode] = root;
  }
  return trees;
}
