import assert from "node:assert/strict";
import { declare, location } from "../../../adapters/render-gpui/scripts/picture-content.mjs";
import { family } from "../../../adapters/render-gpui/scripts/metric-lengths/flutter.mts";
import type { Node } from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
import { withoutCell, cellUses } from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";
export const controls = {
  edges: "edgeConstraint",
  centers: "edgeConstraint",
  sizes: "edgeConstraint",
  depth: "zIndex",
  left: "left",
  top: "top",
} as const;
export type Group = keyof typeof controls;
export const groups = Object.keys(controls) as Group[];
const length = (name: string, value: number) =>
  declare(name, { kind: "length", value, unit: "dp" });
const keyword = (name: string, value: string) => declare(name, { kind: "keyword", value });
const edge = (rule: string) => keyword("edgeConstraint", JSON.stringify(rule));
const depth = (value: number) => declare("zIndex", { kind: "number", value });
function box(
  id: string,
  w: number,
  h: number,
  style: Node["style"],
  children: Node[] = [],
): Node & { tag: string } {
  return {
    kind: "element",
    id,
    tag: "div",
    location,
    children,
    style: [
      length("width", w),
      length("height", h),
      declare("background", {
        kind: "color",
        value: id === "case" ? "#ffffffff" : id === "target" ? "#0060e0ff" : "#000000ff",
      }),
      ...style,
    ],
  };
}
export function setting(group: Group, index: number) {
  const n = [8, 32][index];
  switch (group) {
    case "edges":
      return edge("left = #anchor.right + " + n + ", top = #anchor.top + " + n);
    case "centers":
      return edge(
        "center-x = #anchor.center-x + " + n + ", center-y = #anchor.center-y + " + (n + 32),
      );
    case "sizes":
      return edge(
        "left = #anchor.left, top = #anchor.bottom + 8, width = #anchor.width + " +
          n +
          ", height = #anchor.height + " +
          n,
      );
    case "depth":
      return depth([2, 4][index]);
    case "left":
    case "top":
      return length(group, n);
  }
}
export function scene(group: Group, w: number, h: number, index: number) {
  const target = box("target", 80, 24, []);
  if (group === "sizes") {
    const content = box("inner", 80, 24, []);
    content.style = content.style.filter((d) => d.property !== "background");
    target.children.push(content);
    target.style = target.style.filter((d) => d.property === "background");
  }
  const items = [target];
  if (controls[group] === "edgeConstraint")
    items.unshift(box("anchor", 64, 24, [edge("left = 32, top = 40")]));
  else {
    const absolute = keyword("position", "absolute");
    target.style.push(absolute);
    if (group !== "left") target.style.push(length("left", 32));
    if (group !== "top") target.style.push(length("top", 40));
    if (group === "depth")
      for (const [i, x] of [32, 80].entries())
        items.push(
          box("peer" + i, 32, 40, [
            absolute,
            length("left", x),
            length("top", 32),
            depth(1 + 2 * i),
          ]),
        );
  }
  if (index < 2) target.style.push(setting(group, index));
  return box("case", w, h, [length("fontSize", 18), keyword("fontFamily", family)], items);
}
// Only the target changes. Its sibling may have a rule with the same property.
export function transfer(base: Node, omitted: Node, property: string, id: string) {
  const root = structuredClone(base);
  function visit(n: Node): Node[] {
    return [n, ...n.children.flatMap(visit)];
  }
  const parents = visit(root).filter((n) => n.children.some((c) => c.id === id));
  assert.equal(parents.length, 1);
  const parent = parents[0],
    target = parent.children.find((c) => c.id === id)!;
  assert.ok(!parent.style.some((d) => d.property === property));
  const from = target.style.filter((d) => d.property === property);
  assert.equal(from.length, 1);
  target.style = target.style.filter((d) => d.property !== property);
  assert.deepEqual(root, omitted);
  parent.style.push(from[0]);
  const removed = structuredClone(root);
  target.style.push(keyword(property, "inherit"));
  const cell = "style." + property + "=inherit";
  assert.ok(cellUses(target).has(cell));
  assert.deepEqual(withoutCell(root, cell), removed);
  return { root, removed };
}
