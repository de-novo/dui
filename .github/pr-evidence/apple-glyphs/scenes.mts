import { element, model } from "../apple-metrics/inputs.mts";
import { fill, font, frame } from "../apple-proof/panels.mts";
import { dp, WHITE } from "../../../scripts/platforms/value-cases/given.mts";
import { declare, textNode } from "../../../adapters/render-gpui/scripts/picture-content.mjs";
import { family } from "../../../adapters/render-gpui/scripts/metric-lengths/flutter.mts";
import type { FactElement } from "../../../adapters/render-gpui/scripts/style-cases.mjs";

export const rows = [
  ["plain", "海辺の灯台", family],
  ["column", "海\t辺の灯\t台", family],
  ["invisible", "海\u200b辺の灯", family],
  ["combining", "q\u0301xt", "Helvetica"],
  ["rtl", "אבגד", "Arial Hebrew"],
  ["ligature", "fifififi", "Hoefler Text"],
] as const;
export const variants = { given: 32, other: 40, omitted: undefined };
export const modes = ["normal", "group", "clip"] as const;
const keyword = (property: string, value: string) => declare(property, { kind: "keyword", value });

export function inputs(w: number, h: number) {
  const root = element("case", [frame(0, 0, w, h), font(18), fill(WHITE)]);
  const base = model(root, "../apple-glyphs/Glyphs.swift");
  function wrap(layer: FactElement) {
    return {
      ...base,
      components: [{ ...base.components[0], root: { ...root, children: [layer] } }],
    };
  }
  const models = new Map<string, ReturnType<typeof wrap>>();
  for (const [key, advance] of Object.entries(variants)) {
    const labels = rows.map(([id, text, name], i) => {
      const node = element(id, [
        frame(0, i * 80, 300, 80),
        ["AppKit.NSControl.font", { familyName: { value: name }, pointSize: dp(23) }],
      ]);
      node.style.push(
        keyword("whiteSpace", "pre-wrap"),
        declare("color", { kind: "color", value: "#000000ff" }),
      );
      if (id === "column") node.style.push(keyword("tabStops", "start 61px, end 238px"));
      if (advance !== undefined)
        node.style.push(
          declare("fixedGlyphAdvance", { kind: "length", unit: "dp", value: advance }),
        );
      return { ...node, children: [{ ...textNode(text, id + ".0"), kind: "text" as const }] };
    });
    for (const mode of modes) {
      const group = element("layer", [frame(32, 40, mode === "clip" ? 105 : 300, 480)]);
      if (mode !== "normal") group.style.push(keyword("opacityCompositing", "bounded-group"));
      models.set(
        key + "-" + mode,
        wrap({
          ...group,
          kind: "element",
          children: labels.map((label) => ({ ...label, kind: "element" as const })),
        }),
      );
    }
  }
  return models;
}
