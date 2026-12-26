// The solved AppKit boxes and all pixels are deliberately outside Inputs.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { convertElement } from "../../../scripts/platforms/convert.mjs";
import { BLUE, WHITE, dp, matrix, rect } from "../../../scripts/platforms/value-cases/given.mjs";
import { location } from "../../../adapters/render-gpui/scripts/picture-content.mjs";
import { withoutCell } from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";
import type { Node } from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";

export const groups = {
  alignment: ["opticalInsetTop", "opticalInsetStart", "opticalInsetBottom", "opticalInsetEnd"],
  copies: ["repeatedCopyOffsetX", "repeatedCopyOffsetY"],
};
export type Group = keyof typeof groups;
type Font = { familyName: string; pointSize: number };
type Frame = [number, number, number, number];
type Alignment = { anchors: Frame; insets: Frame };
type Copies = { frame: Frame; tile: Frame; count: number; step: [number, number] };
export type Inputs = { rootFont: Font; localFont: Font } & (
  | { alignment: Alignment }
  | { copies: Copies }
);
export type Fact = [string, unknown];
const from = { syntax: "inline", text: "host", location };
const font = ({ familyName, pointSize }: Font): Fact => [
  "AppKit.NSControl.font",
  { familyName: { value: familyName }, pointSize: dp(pointSize) },
];
const fill = (value: number[]): Fact => ["QuartzCore.CALayer.backgroundColor", value];
const frame = (value: Frame): Fact => ["QuartzCore.CALayer.frame", rect(...value)];

export function element(id: string, facts: Fact[], children: Node[] = []) {
  const { style, unresolvedStyle } = convertElement(
    facts.map(([path, value]) => ({
      platform: "macOS",
      path,
      value,
      from,
      direction: "ltr",
      yAxis: "down",
    })),
  );
  assert.deepEqual(unresolvedStyle ?? [], []);
  return { kind: "element", tag: "div", location, id, style, children };
}

function constraints(
  { anchors, insets: [top, left, bottom, right] }: Alignment,
  sized: boolean,
): Fact[] {
  const facts: Fact[] = ["leadingAnchor", "topAnchor", "trailingAnchor", "bottomAnchor"].map(
    (own, i) => [
      "AppKit.NSLayoutAnchor.constraint(equalTo:constant:)",
      {
        self: { value: own },
        anchor: { value: { item: "superview", attribute: i % 2 ? "topAnchor" : "leadingAnchor" } },
        c: dp(anchors[i]),
      },
    ],
  );
  if (sized)
    for (const i of [2, 3])
      facts[i] = [
        "AppKit.NSLayoutDimension.constraint(equalToConstant:)",
        { self: { value: i === 2 ? "widthAnchor" : "heightAnchor" }, c: dp(anchors[i]) },
      ];
  return [
    ...facts,
    [
      "AppKit.NSView.alignmentRectInsets",
      { top: dp(top), left: dp(left), bottom: dp(bottom), right: dp(right) },
    ],
  ];
}

export function tree(inputs: Inputs, width: number, height: number, sized = false) {
  const local = font(inputs.localFont);
  const child =
    "alignment" in inputs
      ? element("case.0", [local, ...constraints(inputs.alignment, sized), fill(BLUE)])
      : copies(inputs.copies, local);
  return element(
    "case",
    [frame([0, 0, width, height]), font(inputs.rootFont), fill(WHITE)],
    [child],
  );
}

function copies({ frame: area, tile, count, step: [x, y] }: Copies, local: Fact) {
  return element(
    "case.0",
    [
      local,
      frame(area),
      ["QuartzCore.CAReplicatorLayer.instanceCount", count],
      ["QuartzCore.CAReplicatorLayer.instanceTransform", matrix({ x, y })],
    ],
    [element("case.0.0", [frame(tile), fill(BLUE)])],
  );
}

export function controls(base: Node, zero: Node, other: Node, property: string, amount: number) {
  const cell = "style." + property + "=length:dp";
  const omitted = withoutCell(base, cell);
  assert.ok(Number.isFinite(amount) && amount > 0);
  for (const [node, value] of [
    [base, amount],
    [zero, 0],
    [other, amount * 2],
  ] as const) {
    const values = node.children[0].style
      .filter((d) => d.property === property)
      .map((d) => d.value);
    assert.deepEqual(values, [{ kind: "length", value, unit: "dp" }]);
    assert.deepEqual(withoutCell(node, cell), omitted);
  }
  return omitted;
}

export function model(root: Node, source = "reference.swift") {
  const sha256 = createHash("sha256")
    .update(readFileSync(new URL(source, import.meta.url)))
    .digest("hex");
  const size = root.style.find((d) => d.property === "fontSize")?.value.value;
  assert.equal(size, 18);
  return {
    schemaVersion: 1,
    extractor: { name: "apple-metrics", version: "1" },
    files: [{ path: "host", language: "swift", sha256 }],
    components: [{ id: "host#metrics", name: "metrics", location, root }],
    documentStyle: {
      rootFontSize: { value: size, unit: "px" },
      colorScheme: "light",
    },
  };
}
