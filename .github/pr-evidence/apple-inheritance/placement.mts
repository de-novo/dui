import { location, declare } from "../../../adapters/render-gpui/scripts/picture-content.mjs";
import { family } from "../../../adapters/render-gpui/scripts/metric-lengths/flutter.mts";
import type { Node } from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
export const settings = {
  contentHuggingX: [400, 600, 250],
  contentResistanceX: [600, 400, 750],
  contentHuggingY: [400, 600, 250],
  contentResistanceY: [600, 400, 750],
  edgeConstraint: [32, 64, 0],
} as const;
type Property = keyof typeof settings;
export const properties = Object.keys(settings) as Property[];
export const variants = ["given", "other", "omitted"] as const;
const length = (name: string, value: number) =>
  declare(name, { kind: "length", unit: "dp", value });
const keyword = (name: string, value: string) => declare(name, { kind: "keyword", value });
const color = (value: string) => declare("background", { kind: "color", value });
function element(id: string, style: Node["style"], children: Node[] = []): Node & { tag: string } {
  return { kind: "element", tag: "div", location, id, style, children };
}
export function placement(width: number, height: number, property: Property, index: number) {
  const edge = property === "edgeConstraint",
    hug = property.startsWith("contentHugging"),
    vertical = property.endsWith("Y");
  const value = settings[property][index];
  const children = [];
  for (let i = 0; i < (edge ? 1 : 2); i++) {
    const id = "case." + i;
    const inner = element(id + ".0", [
      length("width", vertical ? 24 : 80),
      length("height", vertical ? 80 : 24),
    ]);
    const style = [color("#0060e0ff")];
    if (edge) {
      style.push(length("width", 80), length("height", 24));
      if (index < 2)
        style.push(
          keyword("edgeConstraint", JSON.stringify("left = " + value + ", top = " + (value + 8))),
        );
    } else {
      const target = hug ? 120 : 40,
        priority = (hug ? 300 : 500) + 200 * i;
      const edges = vertical
        ? "left = " + (32 + 48 * i) + ", top = 40, width = 24, height = "
        : "left = 32, top = " + (40 + 48 * i) + ", height = 24, width = ";
      style.push(keyword("edgeConstraint", JSON.stringify(edges + target + " @" + priority)));
      if (index < 2) style.push(declare(property, { kind: "number", value }));
    }
    children.push(element(id, style, [inner]));
  }
  return element(
    "case",
    [
      length("width", width),
      length("height", height),
      length("fontSize", 18),
      keyword("fontFamily", family),
      color("#ffffffff"),
    ],
    children,
  );
}
