import assert from "node:assert/strict";
import { convertElements } from "../../../scripts/platforms/convert.mjs";
import { BLUE, WHITE, dp, rect } from "../../../scripts/platforms/value-cases/given.mjs";
import { declare, location } from "../../../adapters/render-gpui/scripts/picture-content.mjs";
import { family } from "../../../adapters/render-gpui/scripts/metric-lengths/flutter.mts";
import type { Node } from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";

export const sides = { top: 1, bottom: 2, left: 4, right: 8 };
export type Side = keyof typeof sides;
export const edges = Object.keys(sides) as Side[];
export const property = "popoverArrowOffset";
export const direct = "style." + property + "=length:dp";
export const body = [40, 64, 132, 72] as const;
export type Input = {
  key: string;
  base?: number;
  height?: number;
  offset?: number;
  side?: Side;
  ink: "gray" | "blue" | "white";
};

// Independent input list. SDK output never sets the arrow size, offset or body position.
export function controls() {
  const list: Input[] = [{ key: "edge-omitted", base: 24, height: 12, ink: "white" }];
  for (const [name, offset] of [
    ["given", 14],
    ["other", -18],
    ["omitted", undefined],
  ] as const) {
    for (const side of edges) {
      list.push({ key: side + "-" + name, side, offset, base: 24, height: 12, ink: "white" });
    }
    const amount = (a: number, b: number) =>
      name === "given" ? a : name === "other" ? b : undefined;
    list.push(
      { key: "base-" + name, side: "top", base: amount(12, 48), height: 12, ink: "gray" },
      { key: "rise-" + name, side: "top", base: 24, height: amount(6, 24), ink: "gray" },
      { key: "Offset-" + name, side: "top", base: 30, height: 18, offset, ink: "blue" },
      { key: "Width-" + name, side: "top", base: amount(30, 20), height: 18, ink: "blue" },
      { key: "Height-" + name, side: "top", base: 30, height: amount(18, 8), ink: "blue" },
    );
  }
  list.push(
    { key: "white-steep", side: "top", base: 30, height: 18, offset: 14, ink: "white" },
    { key: "blue-diagonal", side: "top", base: 24, height: 12, offset: 14, ink: "blue" },
  );
  return list;
}

export function checkObservation(input: Input, observed: unknown) {
  const side = input.side ?? "top";
  const h = input.height ?? 0;
  const [x, y, w, b] = body;
  assert.deepEqual(observed, {
    frame: [
      x - (side === "left" ? h : 0),
      y - (side === "top" ? h : 0),
      w + (side === "left" || side === "right" ? h : 0),
      b + (side === "top" || side === "bottom" ? h : 0),
    ],
    base: input.base ?? 0,
    height: h,
    edge: sides[side],
    offset: input.offset ?? 0,
  });
}

type Fact = [string, unknown, string?];
function element(
  id: string,
  frame: number[],
  color: number[],
  size: number,
  arrows: Fact[] = [],
): Node & { tag: string } {
  const facts: Fact[] = [
    ["UIView.frame", rect(...frame)],
    ["UIView.backgroundColor", color],
    ...arrows,
  ];
  const [{ style, unresolvedStyle }] = convertElements([
    facts.map(([path, value, unit]) => ({
      platform: "iOS",
      path: "UIKit." + path,
      value,
      ...(unit ? { unit } : {}),
      direction: "ltr",
      yAxis: "down",
      from: { syntax: "inline", text: "control", location },
    })),
  ]);
  assert.deepEqual(unresolvedStyle ?? [], []);
  // Give the otherwise text-free boxes explicit contexts for relative units.
  style.push(
    declare("fontFamily", { kind: "keyword", value: family }),
    declare("fontSize", { kind: "length", ...dp(size) }),
  );
  return { kind: "element", id, tag: "div", style, children: [], location };
}

export function tree(width: number, height: number, input: Input) {
  const black = [0, 0, 0, 255];
  const color = { blue: BLUE, white: WHITE, gray: [192, 192, 192, 255] }[input.ink];
  const facts: Fact[] = [];
  if (input.base !== undefined)
    facts.push(["UIPopoverBackgroundViewMethods.arrowBase()", input.base, "dp"]);
  if (input.height !== undefined)
    facts.push(["UIPopoverBackgroundViewMethods.arrowHeight()", input.height, "dp"]);
  if (input.offset !== undefined)
    facts.push(["UIPopoverBackgroundView.arrowOffset", input.offset, "dp"]);
  const root = element("case", [0, 0, width, height], input.ink === "blue" ? WHITE : black, 18);
  const tile = element("case.0", [...body], color, 23, facts);
  // The fixture sets arrowDirection directly. No anchor, presentation or fallback is involved.
  if (input.side)
    tile.style.push(declare("popoverArrowEdge", { kind: "keyword", value: input.side }));
  root.children.push(tile);
  return root;
}
