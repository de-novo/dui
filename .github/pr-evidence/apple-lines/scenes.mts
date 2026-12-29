// The SDK and the model receive the same authored gap and colors.
// No line metrics or measured row positions enter the source model.
import assert from "node:assert/strict";
import { element, model } from "../apple-metrics/inputs.mts";
import { fill, font, frame } from "../apple-proof/panels.mts";
import { dp, WHITE } from "../../../scripts/platforms/value-cases/given.mts";
import { declare, textNode } from "../../../adapters/render-gpui/scripts/picture-content.mjs";
import { cellUses, withoutCell } from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";
import type { FactElement } from "../../../adapters/render-gpui/scripts/style-cases.mjs";

export const variants = ["given", "other", "omitted"] as const;
export const lengths = [8, 16, undefined];
export const colors = ["#0060e0ff", "#e00060ff", undefined];
export const leading = "style.fontLeading=length:dp";
export const stripe = "style.rowStripeColor=color";

export function inputs(width: number, height: number) {
  function wrap(node: FactElement) {
    const root = element("case", [frame(0, 0, width, height), font(18), fill(WHITE)]);
    const base = model(root, "../apple-lines/Lines.swift");
    return {
      ...base,
      components: [{ ...base.components[0], root: { ...root, children: [node] } }],
    };
  }
  const models = new Map<string, ReturnType<typeof wrap>>();
  for (const [i, name] of variants.entries()) {
    const gap = lengths[i];
    const [path, value] = font(23);
    assert.ok(value && typeof value === "object");
    const label = element("label", [
      frame(32, 40, 300, 240),
      [path, gap === undefined ? value : { ...value, leading: dp(gap) }],
    ]);
    label.style.push(
      declare("whiteSpace", { kind: "keyword", value: "pre-wrap" }),
      declare("color", { kind: "color", value: "#000000ff" }),
    );
    models.set(
      "lines-" + name,
      wrap({
        ...label,
        children: [{ ...textNode("港町\n街灯\n夜明け", "label.0"), kind: "text" }],
      }),
    );
    const rows = Array.from({ length: 6 }, (_, n) =>
      element("row." + n, [frame(0, n * 32, 240, 32)]),
    );
    const table = element("table", [frame(32, 40, 240, 192)], rows);
    if (colors[i]) table.style.push(declare("rowStripeColor", { kind: "color", value: colors[i] }));
    models.set("rows-" + name, wrap(table));
  }
  for (const [prefix, cell] of [
    ["lines-", leading],
    ["rows-", stripe],
  ]) {
    for (const choice of ["given", "other"]) {
      const node = models.get(prefix + choice)!.components[0].root;
      assert.ok(cellUses(node).has(cell), cell);
      assert.deepEqual(withoutCell(node, cell), models.get(prefix + "omitted")!.components[0].root);
    }
  }
  return models;
}
