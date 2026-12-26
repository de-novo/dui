import { element, type Fact } from "../apple-metrics/inputs.mts";
import { BLUE, WHITE, rect, dp } from "../../../scripts/platforms/value-cases/given.mjs";
import { family } from "../../../adapters/render-gpui/scripts/metric-lengths/flutter.mts";
import { declare } from "../../../adapters/render-gpui/scripts/picture-content.mjs";
import type { Node } from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
export const frame = (x: number, y: number, w: number, h: number): Fact => [
  "AppKit.NSView.frame",
  rect(x, y, w, h),
];
export const font = (size: number): Fact => [
  "AppKit.NSControl.font",
  { familyName: { value: family }, pointSize: dp(size) },
];
export const fill = (ink: number[]): Fact => ["QuartzCore.CALayer.backgroundColor", ink];
export const minimums = { given: 40, other: 88, omitted: undefined, zero: 0 };
export function panel(w: number, h: number, solid: boolean, amount?: number) {
  const patches: Node[] = [];
  if (!solid)
    for (const step of [0, 16, 40])
      for (let i = 0; i < 4; i++) {
        const x = i % 2 === 0 ? step : 234 - step,
          y = i < 2 ? step : 194 - step;
        patches.push(element("case.0.0." + patches.length, [frame(x, y, 6, 6), fill(BLUE)]));
      }
  const facts: Fact[] = [frame(20, 20, 240, 200), font(23)];
  if (solid) facts.push(fill(BLUE));
  facts.push([
    "SwiftUICore.View.clipShape(_:style:)",
    {
      shape: {
        value: {
          api: "SwiftUICore.ConcentricRectangle.init(corners:isUniform:)",
          args: {
            corners: {
              value: {
                api: "SwiftUICore.Edge.Corner.Style.concentric(minimum:)",
                args: { minimum: dp(amount ?? 0) },
              },
            },
          },
        },
      },
    },
  ]);
  const tile = element("case.0.0", facts, patches);
  if (amount === undefined)
    tile.style = tile.style.filter((d) => d.property !== "concentricCornerMinimum");
  const parent = element("case.0", [frame(0, 0, 280, 240)], [tile]);
  parent.style.push(declare("borderRadius", { kind: "length", ...dp(24) }));
  return element("case", [frame(0, 0, w, h), font(18), fill(WHITE)], [parent]);
}
