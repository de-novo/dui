// The cells of replaced content: the quadrant image, its geometry and the pixels to sample.
import type { Cell, Json } from "../cells.js";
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

type ReplacedImageGeometry = {
  name: "landscape" | "portrait";
  naturalWidth: number;
  naturalHeight: number;
  contentBox: { x: number; y: number; width: number; height: number };
  objectRect: { x: number; y: number; width: number; height: number };
};

function roundedGeometryValue(value: number): number {
  const integer = Math.round(value);
  if (Math.abs(value - integer) < 1e-9) return integer;
  return Number(value.toFixed(6));
}

function concreteObjectSize(
  fit: string,
  naturalWidth: number,
  naturalHeight: number,
): { width: number; height: number } {
  if (fit === "fill") return { width: REPLACED_BOX_WIDTH, height: REPLACED_BOX_HEIGHT };
  if (fit === "none") return { width: naturalWidth, height: naturalHeight };
  const containScale = Math.min(
    REPLACED_BOX_WIDTH / naturalWidth,
    REPLACED_BOX_HEIGHT / naturalHeight,
  );
  const scale =
    fit === "contain"
      ? containScale
      : fit === "cover"
        ? Math.max(REPLACED_BOX_WIDTH / naturalWidth, REPLACED_BOX_HEIGHT / naturalHeight)
        : fit === "scale-down"
          ? Math.min(1, containScale)
          : 1;
  return { width: naturalWidth * scale, height: naturalHeight * scale };
}

function positionedAxisOffset(axis: Json | undefined, freeSpace: number): number {
  let offset = Number(axis?.alignment ?? 0.5) * freeSpace;
  const lengthOffset = axis?.offset;
  if (!lengthOffset) return offset;
  const amount = Number(lengthOffset.value ?? 0);
  switch (lengthOffset.unit) {
    case "px":
    case "dp":
      return offset + amount;
    case "sp":
      return offset + amount * 1.5;
    case "percent":
      return offset + (amount / 100) * freeSpace;
    default:
      throw new Error(`replaced-content fixture cannot resolve offset unit ${lengthOffset.unit}`);
  }
}

function replacedImageGeometry(
  name: "landscape" | "portrait",
  x: number,
  naturalWidth: number,
  naturalHeight: number,
  fit: string,
  position: Json,
): ReplacedImageGeometry {
  const size = concreteObjectSize(fit, naturalWidth, naturalHeight);
  const objectX = positionedAxisOffset(position.x, REPLACED_BOX_WIDTH - size.width);
  const objectY = positionedAxisOffset(position.y, REPLACED_BOX_HEIGHT - size.height);
  return {
    name,
    naturalWidth,
    naturalHeight,
    contentBox: { x, y: 8, width: REPLACED_BOX_WIDTH, height: REPLACED_BOX_HEIGHT },
    objectRect: {
      x: x + objectX,
      y: 8 + objectY,
      width: size.width,
      height: size.height,
    },
  };
}

function replacedContentGeometry(
  property: string,
  cell: Cell,
): ReplacedImageGeometry[] | undefined {
  let fit: string | undefined;
  let position: Json | undefined;
  if (property === "replacedContentFit" && cell.value?.kind === "keyword") {
    fit = cell.value.keyword;
    if (!["fill", "contain", "cover", "none", "scale-down"].includes(fit)) return undefined;
    position = { kind: "position", x: { alignment: 0.5 }, y: { alignment: 0.5 } };
  }
  if (property === "replacedContentPosition" && cell.value?.kind === "position") {
    fit = "contain";
    position = positionCellValue(cell.value.form);
  }
  if (!fit || !position) return undefined;
  return [
    replacedImageGeometry("landscape", 8, 48, 24, fit, position),
    replacedImageGeometry("portrait", 88, 24, 48, fit, position),
  ];
}

function roundedRect(rect: { x: number; y: number; width: number; height: number }): Json {
  return {
    x: roundedGeometryValue(rect.x),
    y: roundedGeometryValue(rect.y),
    width: roundedGeometryValue(rect.width),
    height: roundedGeometryValue(rect.height),
  };
}

export function replacedReferenceGeometry(property: string, cell: Cell): Json | undefined {
  const images = replacedContentGeometry(property, cell)?.map((image) => ({
    name: image.name,
    naturalWidth: image.naturalWidth,
    naturalHeight: image.naturalHeight,
    contentBox: roundedRect(image.contentBox),
    concreteObject: roundedRect(image.objectRect),
  }));
  return images ? { coordinateSpace: "targetStage", images } : undefined;
}

function expectedReplacedColor(x: number, y: number, image: ReplacedImageGeometry): string {
  const rect = image.objectRect;
  if (x < rect.x || x >= rect.x + rect.width || y < rect.y || y >= rect.y + rect.height) {
    return "#dddddd";
  }
  const horizontal = (x - rect.x) / rect.width;
  const vertical = (y - rect.y) / rect.height;
  if (vertical < REPLACED_SPLIT_Y) return horizontal < REPLACED_SPLIT_X ? "#ff0000" : "#ffff00";
  return horizontal < REPLACED_SPLIT_X ? "#0000ff" : "#008000";
}

type ReplacedCandidate = { x: number; y: number; color: string; margin: number };

function replacedCandidates(image: ReplacedImageGeometry): ReplacedCandidate[] {
  const candidates: ReplacedCandidate[] = [];
  const box = image.contentBox;
  const rect = image.objectRect;
  const splitX = rect.x + rect.width * REPLACED_SPLIT_X;
  const splitY = rect.y + rect.height * REPLACED_SPLIT_Y;
  for (let y = box.y; y < box.y + box.height; y += 1) {
    for (let x = box.x; x < box.x + box.width; x += 1) {
      const centerX = x + 0.5;
      const centerY = y + 0.5;
      const margin = Math.min(
        Math.abs(centerX - splitX),
        Math.abs(centerY - splitY),
        Math.abs(centerX - rect.x),
        Math.abs(centerX - (rect.x + rect.width)),
        Math.abs(centerY - rect.y),
        Math.abs(centerY - (rect.y + rect.height)),
        Math.abs(centerX - box.x),
        Math.abs(centerX - (box.x + box.width)),
        Math.abs(centerY - box.y),
        Math.abs(centerY - (box.y + box.height)),
      );
      if (margin < 1.75) continue;
      candidates.push({
        x,
        y,
        color: expectedReplacedColor(centerX, centerY, image),
        margin,
      });
    }
  }
  return candidates;
}

function chooseReplacedSamples(image: ReplacedImageGeometry): ReplacedCandidate[] {
  const candidates = replacedCandidates(image);
  const box = image.contentBox;
  const chosen = new Map<string, ReplacedCandidate>();
  const add = (candidate: ReplacedCandidate | undefined) => {
    if (candidate) chosen.set(`${candidate.x},${candidate.y}`, candidate);
  };
  for (let row = 0; row < 4; row += 1) {
    for (let column = 0; column < 4; column += 1) {
      const x0 = box.x + Math.floor((column * box.width) / 4);
      const x1 = box.x + Math.floor(((column + 1) * box.width) / 4);
      const y0 = box.y + Math.floor((row * box.height) / 4);
      const y1 = box.y + Math.floor(((row + 1) * box.height) / 4);
      const centerX = (x0 + x1) / 2;
      const centerY = (y0 + y1) / 2;
      const inBin = candidates.filter(
        (candidate) =>
          candidate.x >= x0 && candidate.x < x1 && candidate.y >= y0 && candidate.y < y1,
      );
      inBin.sort(
        (a, b) =>
          (a.x + 0.5 - centerX) ** 2 +
          (a.y + 0.5 - centerY) ** 2 -
          ((b.x + 0.5 - centerX) ** 2 + (b.y + 0.5 - centerY) ** 2),
      );
      add(inBin[0]);
    }
  }
  const bestByColor = new Map<string, ReplacedCandidate>();
  for (const candidate of candidates) {
    const current = bestByColor.get(candidate.color);
    if (!current || candidate.margin > current.margin) bestByColor.set(candidate.color, candidate);
  }
  for (const candidate of bestByColor.values()) add(candidate);
  return [...chosen.values()].sort((a, b) => a.y - b.y || a.x - b.x);
}

export function replacedPixelAssertions(property: string, cell: Cell): Json[] {
  return (replacedContentGeometry(property, cell) ?? []).flatMap((image) =>
    chooseReplacedSamples(image).map((candidate) => ({
      type: "pixel",
      x: candidate.x,
      y: candidate.y,
      color: candidate.color,
      tolerance: 2,
    })),
  );
}
