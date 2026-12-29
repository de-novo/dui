import { element, model } from "../apple-metrics/inputs.mts";
import { frame, fill, font } from "../apple-proof/panels.mts";
import { BLUE, WHITE } from "../../../scripts/platforms/value-cases/given.mts";
import { declare } from "../../../adapters/render-gpui/scripts/picture-content.mjs";
import type { Node } from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";

export const property = "overflowClipRadius";
export const cell = "style." + property + "=";
export const variants = { given: 40, other: 88, omitted: undefined, zero: 0 };
const keyword = (p: string, value: string) => declare(p, { kind: "keyword", value });

// Compare clipping the children independently of any background or border radius.
export function scene(w: number, h: number, solid: boolean, radius?: number) {
  const parts: Node[] = [];
  if (solid) parts.push(element("ink", [frame(0, 0, 240, 200), fill(BLUE)]));
  else
    for (const step of [0, 16, 40])
      for (let i = 0; i < 4; i++) {
        const x = i % 2 === 0 ? step : 234 - step,
          y = i < 2 ? step : 194 - step;
        parts.push(element("ink." + parts.length, [frame(x, y, 6, 6), fill(BLUE)]));
      }
  const panel = element("panel", [frame(20, 20, 240, 200), font(23)], parts);
  panel.style.push(keyword("overflowX", "clip"), keyword("overflowY", "clip"));
  if (radius !== undefined) {
    if (!Number.isFinite(radius) || radius < 0)
      throw new RangeError("expected a nonnegative finite radius");
    panel.style.push(declare(property, { kind: "length", value: radius, unit: "dp" }));
  }
  return model(
    element("case", [frame(0, 0, w, h), font(18), fill(WHITE)], [panel]),
    "../apple-treatments/References.swift",
  );
}
