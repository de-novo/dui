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
type Alignment = { anchors?: Frame; insets: Frame };
type Copies = { frame: Frame; tile: Frame; count: number; step: [number, number] };
export type Inputs = { rootFont: Font; localFont: Font; rtl?: boolean; physical?: Frame } & (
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

export function element(id: string, facts: Fact[], children: Node[] = [], rtl = false) {
  const { style, unresolvedStyle } = convertElement(
    facts.map(([path, value]) => ({
      platform: "macOS",
      path,
      value,
      from,
      direction: rtl ? "rtl" : "ltr",
      yAxis: "down",
    })),
  );
  assert.deepEqual(unresolvedStyle ?? [], []);
  return { kind: "element", tag: "div", location, id, style, children };
}

function constraints(anchors: Frame, sized: boolean, rtl: boolean): Fact[] {
  const start = rtl ? "leftAnchor" : "leadingAnchor";
  const end = rtl ? "rightAnchor" : "trailingAnchor";
  return [start, "topAnchor", end, "bottomAnchor"].map((own, i) => {
    if (sized && i >= 2)
      return [
        "AppKit.NSLayoutDimension.constraint(equalToConstant:)",
        { self: { value: i === 2 ? "widthAnchor" : "heightAnchor" }, c: dp(anchors[i]) },
      ];
    return [
      "AppKit.NSLayoutAnchor.constraint(equalTo:constant:)",
      {
        self: { value: own },
        anchor: { value: { item: "superview", attribute: i % 2 ? "topAnchor" : start } },
        c: dp(anchors[i]),
      },
    ];
  });
}

export function tree(inputs: Inputs, width: number, height: number, sized = false) {
  const { rtl = false, physical } = inputs;
  const writing: Fact[] = rtl ? [["AppKit.NSControl.baseWritingDirection", "rightToLeft"]] : [];
  const local = font(inputs.localFont);
  let child: Node;
  if ("alignment" in inputs) {
    const {
      anchors,
      insets: [top, left, bottom, right],
    } = inputs.alignment;
    assert.ok(!!anchors !== !!physical);
    const place: Fact[] = anchors
      ? constraints(anchors, sized, rtl)
      : [["AppKit.NSView.frame", rect(...physical!)]];
    child = element(
      "case.0",
      [
        local,
        ...writing,
        ...place,
        [
          "AppKit.NSView.alignmentRectInsets",
          { top: dp(top), left: dp(left), bottom: dp(bottom), right: dp(right) },
        ],
        fill(BLUE),
      ],
      [],
      rtl,
    );
  } else child = copies(inputs.copies, local);
  return element(
    "case",
    [frame([0, 0, width, height]), font(inputs.rootFont), ...writing, fill(WHITE)],
    [child],
    rtl,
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
