// The cells of replaced content: the quadrant image, and the position values.
import type { Json } from "../cells.js";
import { bareLength } from "../clip-shape-values.js";
import { color, decl, keyword, length, type SceneNode } from "../fixturelib.js";

const REPLACED_BOX_WIDTH = 56;
const REPLACED_BOX_HEIGHT = 40;
// The image quadrant boundaries are deliberately off-center. Centered boundaries make
// fill and cover indistinguishable when the object is centered, because both scale the
// same proportional features onto the box center.
const REPLACED_SPLIT_X = 1 / 4;
const REPLACED_SPLIT_Y = 1 / 4;

function quadrantImage(width: number, height: number): string {
  const splitX = width * REPLACED_SPLIT_X;
  const splitY = height * REPLACED_SPLIT_Y;
  const svg =
    `<svg xmlns='http://www.w3.org/2000/svg' width='${width}' height='${height}' viewBox='0 0 ${width} ${height}' preserveAspectRatio='none'>` +
    `<rect width='${splitX}' height='${splitY}' fill='#ff0000'/>` +
    `<rect x='${splitX}' width='${width - splitX}' height='${splitY}' fill='#ffff00'/>` +
    `<rect y='${splitY}' width='${splitX}' height='${height - splitY}' fill='#0000ff'/>` +
    `<rect x='${splitX}' y='${splitY}' width='${width - splitX}' height='${height - splitY}' fill='#008000'/>` +
    `</svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}

function replacedImageNode(
  id: string,
  x: number,
  naturalWidth: number,
  naturalHeight: number,
  target: boolean,
  fit?: string,
): SceneNode {
  const src = quadrantImage(naturalWidth, naturalHeight);
  return {
    id,
    tag: "img",
    target,
    cellTarget: !target,
    props: {
      src,
      assetSrc: src,
      alt: "",
      intrinsicWidth: naturalWidth,
      intrinsicHeight: naturalHeight,
    },
    style: [
      decl("position", keyword("absolute")),
      decl("left", length(x)),
      decl("top", length(8)),
      decl("width", length(REPLACED_BOX_WIDTH)),
      decl("height", length(REPLACED_BOX_HEIGHT)),
      decl("background", color("#dddddd")),
      ...(fit ? [decl("replacedContentFit", keyword(fit))] : []),
    ],
  };
}

// One cell exercises the same value on a landscape source (48x24) and a portrait
// source (24x48). The boxes are deliberately 56x40 so fill, contain, cover, none and
// scale-down produce visibly different concrete object rectangles on both ratios.
export function replacedContentScene(fit?: string): SceneNode {
  return {
    id: "root",
    tag: "div",
    style: [
      decl("width", length(160)),
      decl("height", length(100)),
      decl("background", color("#ffffff")),
      decl("position", keyword("relative")),
    ],
    children: [
      replacedImageNode("target", 8, 48, 24, true, fit),
      replacedImageNode("target-portrait", 88, 24, 48, false, fit),
    ],
  };
}

export function positionCellValue(form: string): Json {
  switch (form) {
    case "keyword":
      // bottom right in the source grammar; the model stores the axis meaning.
      return { kind: "position", x: { alignment: 1 }, y: { alignment: 1 } };
    case "percentage":
      return { kind: "position", x: { alignment: 0.25 }, y: { alignment: 0.75 } };
    case "length":
      return {
        kind: "position",
        x: { alignment: 0, offset: bareLength(10) },
        y: { alignment: 0, offset: bareLength(20) },
      };
    case "edge-offset":
      return {
        kind: "position",
        x: { alignment: 1, offset: bareLength(-10) },
        y: { alignment: 1, offset: bareLength(-20) },
      };
    default:
      throw new Error(`unknown position cell ${form}`);
  }
}
