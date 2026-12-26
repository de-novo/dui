// Only the SDK arguments enter the model. The reference pixels and final
// rectangles are independent observations.
import assert from "node:assert/strict";
import { convertElements } from "../../../scripts/platforms/convert.mjs";
import type { Node } from "./metric-lengths/proof.mts";

type Frame = [number, number, number, number];
export type Inputs = {
  count: number;
  frame: Frame;
  outer?: number[];
  tint?: number[];
  step: [number, number];
  rootSize: number;
  tiles: { frame: Frame; color: number[] }[];
};
const location = { file: "host", line: 1, column: 1, start: 0, end: 1 };
const from = { syntax: "inline", text: "host", location };
type Argument = [string, unknown];
const layer = "QuartzCore.CALayer.";
const copies = "QuartzCore.CAReplicatorLayer.";
const dp = (value: number) => ({ value, unit: "dp" });
const frame = ([x, y, width, height]: Frame): Argument => [
  layer + "frame",
  { x: dp(x), y: dp(y), width: dp(width), height: dp(height) },
];
const fill = (rgba: number[]): Argument => [layer + "backgroundColor", rgba];
const tint = (rgba: number[]): Argument => [copies + "instanceColor", rgba];

export function copyTree(input: Inputs, width: number, height: number): Node {
  const [x, y] = input.step;
  const outer: Argument[] = [frame([0, 0, width, height]), fill([255, 255, 255, 255])];
  if (input.outer) outer.push(tint(input.outer));
  const inner: Argument[] = [
    frame(input.frame),
    [copies + "instanceCount", input.count],
    [copies + "instanceTransform", [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, 0, 1]],
  ];
  if (input.tint) inner.push(tint(input.tint));
  const args = [outer, inner, ...input.tiles.map((tile) => [frame(tile.frame), fill(tile.color)])];
  const converted = convertElements(
    args.map((facts) =>
      facts.map(([path, value]) => ({
        platform: "macOS",
        path,
        value,
        from,
        direction: "ltr",
        yAxis: "down",
      })),
    ),
  );
  function element(index: number, id: string, children: Node[] = []): Node & { tag: string } {
    const { style, unresolvedStyle } = converted[index];
    assert.deepEqual(unresolvedStyle ?? [], []);
    return { kind: "element", tag: "div", id, style, location, children };
  }
  const tiles = input.tiles.map((_, i) => element(i + 2, "case.0." + i));
  return element(0, "case", [element(1, "case.0", tiles)]);
}
