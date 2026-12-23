import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { deriveCells, repoRoot, type Cell, type Json, type PropertyAcceptance } from "./cells.js";
import { cellRow, type CellRow } from "./cell-rows/index.js";
import { cellFont } from "./cell-fonts.js";
import { ROOT_FONT_UNIT_EXAMPLES } from "./cell-rows/kit.js";
import { withoutProofReason } from "./cell-rows/without-proof.js";
import { findingReason } from "./cell-rows/findings.js";
import { isPendingRow } from "./cell-rows/pending.js";
import { chromeExecutable } from "./chrome.js";
import { bareLength, clip, clipShapeCellValue } from "./clip-shape-values.js";
import { buildSpecialCell } from "./special.js";
import { FixtureWriter } from "./fixture-store.js";
import {
  BASELINE_STAGE,
  LENGTH_EXAMPLES,
  REFERENCE_STAGE,
  TARGET_STAGE,
  VIEWS,
  boxScene,
  color,
  decl,
  flexChildScene,
  flexContainerScene,
  gridScene,
  keyword,
  length,
  listScene,
  multicolScene,
  number,
  overflowScene,
  positionScene,
  svgPaintScene,
  prepareScene,
  sceneArtifacts,
  sceneChildren,
  tableScene,
  textScene,
  type SceneNode,
} from "./fixturelib.js";

/**
 * Properties of the shared scenes whose drawing Chrome rasterizes by page position: a blur
 * of the backdrop samples the page around the box at its place, so the reference and the
 * baseline are captured in turn where the target is.
 */
const STAGES_IN_TURN = new Set(["backdropBlur"]);

const DECORATION_LENGTH_PROPERTIES = new Set(["textDecorationThickness", "textUnderlineOffset"]);

function decorationLengthExample(unit: string): number {
  if (unit === "percent") return 10;
  if (unit === "rem" || unit === "em") return 0.125;
  if (unit === "pt") return 1.5;
  if (unit === "sp") return 1.5;
  if (["ch", "ex", "cap", "ic", "lh", "rlh", "rex", "rch", "rcap", "ric"].includes(unit))
    return 0.2;
  if (
    [
      "vw",
      "vh",
      "svw",
      "svh",
      "lvw",
      "lvh",
      "dvw",
      "dvh",
      "vmin",
      "vmax",
      "cqw",
      "cqh",
      "cqi",
      "cqb",
      "cqmin",
      "cqmax",
    ].includes(unit)
  ) {
    return 0.5;
  }
  return 2;
}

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
function replacedContentScene(fit?: string): SceneNode {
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

function positionCellValue(form: string): Json {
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

function replacedReferenceGeometry(property: string, cell: Cell): Json | undefined {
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

function replacedPixelAssertions(property: string, cell: Cell): Json[] {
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

function valueForCell(cell: Cell): Json {
  const value = cell.value;
  if (!value) throw new Error(`not a style cell: ${cell.id}`);
  if (value.kind === "keyword") return keyword(value.keyword);
  if (value.kind === "length") {
    const decoration = DECORATION_LENGTH_PROPERTIES.has(cell.property ?? "");
    const row = cellRow(cell.property ?? "");
    const own = row
      ? (row.lengthAmount?.(value.unit) ?? ROOT_FONT_UNIT_EXAMPLES[value.unit])
      : undefined;
    return length(
      value.value ??
        own ??
        (decoration ? decorationLengthExample(value.unit) : (LENGTH_EXAMPLES[value.unit] ?? 24)),
      value.unit,
    );
  }
  if (value.kind === "clamp") {
    if (DECORATION_LENGTH_PROPERTIES.has(cell.property ?? "")) {
      return {
        kind: "clamp",
        min: bareLength(1),
        preferred: bareLength(2),
        max: bareLength(4),
      };
    }
    return {
      kind: "clamp",
      min: bareLength(12),
      preferred: bareLength(24),
      max: bareLength(40),
    };
  }
  if (value.kind === "number") {
    const amounts: Record<string, number> = {
      order: 2,
      grow: 1,
      shrink: 1,
      opacity: 0.5,
      fillOpacity: 0.5,
      strokeOpacity: 0.5,
      strokeMiterlimit: 6,
      fontWeight: 700,
      lineHeight: 1.4,
      zIndex: 2,
      gridColumnStart: 2,
      gridColumnEnd: -1,
      gridColumnSpan: 2,
      gridRowStart: 2,
      gridRowEnd: -1,
      gridRowSpan: 2,
    };
    const own = cellRow(cell.property ?? "")?.numbers?.[0];
    return number(own ?? amounts[cell.property ?? ""] ?? 2);
  }
  if (value.kind === "color") return color("#0080ff");
  if (value.kind === "tracks") {
    return { kind: "tracks", tracks: [bareLength(28), { fr: 1 }, "auto"] };
  }
  if (value.kind === "gridAreas") {
    return {
      kind: "gridAreas",
      rows: [
        [null, "rail"],
        ["foot", null],
      ],
    };
  }
  if (value.kind === "gridLine") {
    return { kind: "gridLine", name: "rail" };
  }
  if (value.kind === "track") {
    const tracks: Record<string, unknown[]> = {
      length: [bareLength(34), bareLength(18)],
      fr: [{ fr: 1 }, { fr: 2 }],
      auto: ["auto", bareLength(18)],
      "min-content": ["min-content", bareLength(18)],
      "max-content": ["max-content", bareLength(18)],
      minmax: [{ min: bareLength(16), max: { fr: 1 } }, bareLength(18)],
    };
    return { kind: "tracks", tracks: tracks[value.trackKind] };
  }
  if (value.kind === "transforms") {
    return {
      kind: "transforms",
      operations: [
        { translate: { x: bareLength(8), y: bareLength(4) } },
        { scale: { x: 1.2, y: 1.2 } },
        { rotate: { degrees: 8 } },
      ],
    };
  }
  if (value.kind === "transform") {
    const operations: Record<string, Json> = {
      translate: { translate: { x: bareLength(12), y: bareLength(7) } },
      scale: { scale: { x: 1.35, y: 0.75 } },
      rotate: { rotate: { degrees: 12 } },
    };
    return { kind: "transforms", operations: [operations[value.operation]] };
  }
  if (value.kind === "filters") {
    return {
      kind: "filters",
      operations: [
        { kind: "blur", radius: bareLength(3) },
        { kind: "brightness", amount: 1.4 },
      ],
    };
  }
  if (value.kind === "filter") {
    const operations: Record<string, Json> = {
      blur: { kind: "blur", radius: bareLength(4) },
      brightness: { kind: "brightness", amount: 1.6 },
      contrast: { kind: "contrast", amount: 0.4 },
      dropShadow: {
        kind: "dropShadow",
        x: bareLength(4),
        y: bareLength(3),
        blur: bareLength(2),
        color: "#d02020",
      },
      grayscale: { kind: "grayscale", amount: 1 },
      hueRotate: { kind: "hueRotate", degrees: 120 },
      invert: { kind: "invert", amount: 0.8 },
      opacity: { kind: "opacity", amount: 0.4 },
      saturate: { kind: "saturate", amount: 3 },
      sepia: { kind: "sepia", amount: 1 },
    };
    // A backdrop made see-through still lies on itself, and the shadow of an opaque one
    // lies under it: the opacity cell fades an inversion of it, and the shadow cell falls
    // from a half see-through one. Both show in either property.
    const before: Record<string, Json[]> = {
      opacity: [{ kind: "invert", amount: 1 }],
      dropShadow: [{ kind: "opacity", amount: 0.5 }],
    };
    return {
      kind: "filters",
      operations: [...(before[value.operation] ?? []), operations[value.operation]],
    };
  }
  if (value.kind === "fillLayers") {
    return {
      kind: "fillLayers",
      layers: [
        {
          paint: {
            kind: "linearGradient",
            angle: 90,
            stops: [{ color: "#0080ff" }, { color: "#00cc66" }],
          },
        },
      ],
    };
  }
  if (value.kind === "clipShape") return clipShapeCellValue(value.shape);
  if (value.kind === "scrollbarColor") {
    return {
      kind: "scrollbarColor",
      thumb: "#cc3300",
      track: "#2244cc",
    };
  }
  if (value.kind === "fontFeatures") {
    return {
      kind: "fontFeatures",
      settings: [
        { tag: "kern", value: 0 },
        { tag: "tnum", value: 1 },
      ],
    };
  }
  if (value.kind === "fontVariationAxes") {
    return {
      kind: "fontVariationAxes",
      axes: [
        { tag: "opsz", value: 14, origin: "optical-sizing" },
        { tag: "wght", value: 650, origin: "font-matching" },
      ],
    };
  }
  if (value.kind === "dashPattern") {
    return {
      kind: "dashPattern",
      dashes: [
        { value: 12, unit: "px" },
        { value: 6, unit: "px" },
      ],
    };
  }
  if (value.kind === "borderSpacing") {
    return {
      kind: "borderSpacing",
      horizontal: { kind: "dimension", value: 8, unit: "px" },
      vertical: { kind: "dimension", value: 4, unit: "px" },
    };
  }
  if (value.kind === "position") return positionCellValue(value.form);
  if (value.kind === "text") {
    if (cell.property === "fontFamily") return keyword("DuiMissingFixtureFont, serif");
    if (cell.property === "listStyleType") return keyword("square");
    return keyword("4px 4px 0 2px #0000ff, -3px -3px 0 #ff0000");
  }
  if (value.kind === "inherit") return keyword("inherit");
  if (value.kind === "token") {
    return {
      kind: "token",
      token: "src/Fixture.tsx#cellToken",
      resolved: representativeValue(cell.property ?? "width"),
    };
  }
  if (value.kind === "unresolved") {
    return {
      kind: "unresolved",
      text: `${cell.property}: unresolved fixture`,
      reason: "cell fixture",
    };
  }
  throw new Error("unsupported cell value");
}

function representativeValue(property: string): Json {
  const values: Record<string, Json> = {
    display: keyword("flex"),
    float: keyword("right"),
    clear: keyword("both"),
    gridColumnMinimum: length(30),
    order: number(2),
    overflowX: keyword("hidden"),
    direction: keyword("row"),
    alignItems: keyword("center"),
    justifyContent: keyword("spaceBetween"),
    justifyItems: keyword("center"),
    justifySelf: keyword("end"),
    alignSelf: keyword("end"),
    alignContent: keyword("spaceAround"),
    wrap: keyword("wrap"),
    grow: number(1),
    shrink: number(1),
    flexBasis: length(36),
    rowGap: length(8),
    columnGap: length(9),
    columnCount: number(2),
    columnWidth: length(80),
    columnFill: keyword("balance"),
    columnSpan: keyword("none"),
    breakInside: keyword("avoid"),
    gap: length(7),
    paddingTop: length(6),
    paddingBottom: length(7),
    paddingStart: length(8),
    paddingEnd: length(9),
    marginTop: length(5),
    marginBottom: length(6),
    marginStart: length(7),
    marginEnd: length(8),
    width: length(44),
    height: length(34),
    minWidth: length(38),
    maxWidth: length(90),
    minHeight: length(28),
    maxHeight: length(70),
    color: color("#cc0000"),
    background: color("#3366cc"),
    backgroundClip: keyword("padding-box"),
    borderColor: color("#008000"),
    opacity: number(0.5),
    zoom: number(2),
    fontFamily: keyword("serif"),
    fontSize: length(24),
    fontWeight: number(700),
    fontStyle: keyword("italic"),
    lineHeight: number(1.4),
    letterSpacing: length(2),
    textAlign: keyword("end"),
    textDecorationLine: keyword("underline"),
    textDecorationColor: color("#cc0000"),
    textDecorationStyle: keyword("double"),
    textDecorationThickness: length(2),
    textUnderlineOffset: length(3),
    textUnderlinePosition: keyword("under"),
    textDecorationSkipInk: keyword("none"),
    borderCollapse: keyword("collapse"),
    tableLayout: keyword("fixed"),
    borderSpacing: {
      kind: "borderSpacing",
      horizontal: { kind: "dimension", value: 8, unit: "px" },
      vertical: { kind: "dimension", value: 4, unit: "px" },
    },
    captionSide: keyword("bottom"),
    verticalAlign: keyword("top"),
    textTransform: keyword("uppercase"),
    whiteSpace: keyword("pre"),
    wordBreak: keyword("break-all"),
    overflowWrap: keyword("break-word"),
    backdropBlur: length(3),
    position: keyword("absolute"),
    top: length(9),
    right: length(8),
    bottom: length(7),
    left: length(6),
    zIndex: number(2),
    dotRadius: length(2),
    dotColor: color("#ff0000"),
    tileWidth: length(12),
    tileHeight: length(10),
    shadowX: length(4),
    shadowY: length(5),
    shadowBlur: length(3),
    shadowSpread: length(1),
    shadowColor: color("#0000ff"),
    boxShadow: keyword("4px 4px 0 #0000ff"),
    borderTopLeftRadius: length(7),
    borderTopRightRadius: length(8),
    borderBottomRightRadius: length(9),
    borderBottomLeftRadius: length(10),
    borderStyle: keyword("dashed"),
    borderTopWidth: length(4),
    borderTopColor: color("#ff0000"),
    borderTopStyle: keyword("dashed"),
    borderRightWidth: length(5),
    borderRightColor: color("#00aa00"),
    borderRightStyle: keyword("dotted"),
    borderBottomWidth: length(6),
    borderBottomColor: color("#0000ff"),
    borderBottomStyle: keyword("double"),
    borderLeftWidth: length(3),
    borderLeftColor: color("#aa00aa"),
    borderLeftStyle: keyword("groove"),
    borderRadius: length(8),
    borderWidth: length(4),
    outlineWidth: length(4),
    outlineStyle: keyword("dashed"),
    outlineColor: color("#ff0000"),
    outlineOffset: length(3),
    overflowY: keyword("hidden"),
    writingDirection: keyword("rtl"),
    boxSizing: keyword("border-box"),
    gridTemplateColumns: { kind: "tracks", tracks: [bareLength(30), { fr: 1 }] },
    gridTemplateRows: { kind: "tracks", tracks: [bareLength(22), { fr: 1 }] },
    gridTemplateAreas: {
      kind: "gridAreas",
      rows: [
        [null, "rail"],
        ["foot", null],
      ],
    },
    gridAutoFlow: keyword("column"),
    gridAutoColumns: { kind: "tracks", tracks: [bareLength(32), bareLength(40)] },
    gridAutoRows: { kind: "tracks", tracks: [bareLength(24), bareLength(18)] },
    gridColumnStart: number(2),
    gridColumnEnd: number(-1),
    gridColumnSpan: number(2),
    gridRowStart: number(2),
    gridRowEnd: number(-1),
    gridRowSpan: number(2),
    transform: {
      kind: "transforms",
      operations: [{ translate: { x: bareLength(8), y: bareLength(5) } }],
    },
    clipShape: clipShapeCellValue("insetRound"),
    fillPaint: color("#112233"),
    fillOpacity: number(0.5),
    strokePaint: color("#112233"),
    strokeWidth: length(4),
    strokeLineCap: keyword("round"),
    strokeLineJoin: keyword("round"),
    strokeMiterlimit: number(8),
    strokeDashArray: {
      kind: "dashPattern",
      dashes: [
        { value: 10, unit: "px" },
        { value: 5, unit: "px" },
      ],
    },
    strokeDashOffset: length(3),
    strokeOpacity: number(0.5),
    transformOriginX: length(20, "percent"),
    transformOriginY: length(30, "percent"),
    isolation: keyword("isolate"),
    fontOpticalSize: length(22),
    fontFeatures: {
      kind: "fontFeatures",
      settings: [
        { tag: "kern", value: 0 },
        { tag: "tnum", value: 1 },
      ],
    },
    fontVariationAxes: {
      kind: "fontVariationAxes",
      axes: [
        { tag: "opsz", value: 14, origin: "optical-sizing" },
        { tag: "wght", value: 650, origin: "font-matching" },
      ],
    },
    lineSpacing: length(4),
    aspectRatio: number(1.5),
    appearance: keyword("none"),
    containerType: keyword("inline-size"),
    colorScheme: keyword("dark"),
    visibility: keyword("hidden"),
    tabSize: number(4),
    listStyleType: keyword("square"),
    listStylePosition: keyword("inside"),
    inlineTruncation: keyword("ellipsis"),
    maxLines: number(2),
    blockEllipsis: keyword("ellipsis"),
    textIndent: length(12),
    lineBreakStrategy: keyword("balance"),
    fieldSizing: keyword("content"),
    replacedContentFit: keyword("cover"),
    replacedContentPosition: positionCellValue("keyword"),
    fillLayers: {
      kind: "fillLayers",
      layers: [{ paint: { kind: "solid", color: "#3366cc" } }],
    },
    scrollbarWidth: keyword("thin"),
    scrollbarGutter: keyword("stable"),
    scrollbarColor: { kind: "scrollbarColor", thumb: "#cc3300", track: "#2244cc" },
  };
  const value = values[property] ?? cellRow(property)?.value;
  if (!value) throw new Error(`missing representative value for ${property}`);
  return value;
}

/** Value kinds whose contrast the generic rules below derive from the tested amount. */
const DERIVED_CONTRAST_KINDS = new Set(["length", "clamp", "color"]);

/**
 * The contrast of a table row. Token and inherit cells resolve to the row's value, so they
 * contrast with the row's contrast; any other keyword contrasts with the row's value, which
 * the scene shows, unless it is that value. Narrow number ranges have their own pair.
 */
function rowContrast(row: CellRow, test: Json): Json | undefined {
  if (test.kind === "number" && row.numbers) return number(row.numbers[1]);
  if (test.kind === "length" && row.lengthContrast)
    return length(row.lengthContrast(Number(test.value)), String(test.unit));
  if (DERIVED_CONTRAST_KINDS.has(test.kind) || test.kind === "number") return undefined;
  const same = (left: Json, right: Json) => JSON.stringify(left) === JSON.stringify(right);
  if (test.kind === "token" || (test.kind === "keyword" && test.value === "inherit"))
    return row.contrast;
  const own = test.kind === "keyword" ? row.keywordContrast?.[String(test.value)] : undefined;
  if (own) return own;
  return same(test, row.value) ? row.contrast : row.value;
}

function differentValue(
  property: string,
  test: Json,
  accepted: PropertyAcceptance | undefined,
): Json {
  const row = cellRow(property);
  const own = row ? rowContrast(row, test) : undefined;
  if (own) return own;
  if (
    (IMPLICIT_GRID.has(property) ||
      property === "scrollbarWidth" ||
      property === "scrollbarColor" ||
      property === "scrollbarGutter") &&
    test.kind === "token"
  )
    return differentValue(property, test.resolved, accepted);
  if (property === "backgroundClip")
    return keyword(test.value === "content-box" ? "border-box" : "content-box");
  if (property === "overflowWrap" && test.kind === "token") return keyword("normal");
  if (property === "replacedContentFit" && test.kind === "token")
    return differentValue(property, test.resolved, accepted);
  if (
    property === "replacedContentPosition" &&
    (test.kind === "token" || (test.kind === "keyword" && test.value === "inherit"))
  )
    return positionCellValue("percentage");
  // `auto` and `none` both leave a largest size unlimited; a length limits the box.
  if (
    (property === "maxWidth" || property === "maxHeight") &&
    test.kind === "keyword" &&
    (test.value === "auto" || test.value === "none")
  )
    return length(30);
  if (property === "display")
    return keyword(test.kind === "keyword" && test.value === "none" ? "flex" : "none");
  if (property === "listStyleType")
    return keyword(test.kind === "keyword" && test.value === "none" ? "square" : "none");
  if (property === "wordBreak" && test.kind === "token") return keyword("normal");
  // Without pages or regions, `avoid-page` and `avoid-region` break a column as `auto` does.
  if (
    property === "breakInside" &&
    test.kind === "keyword" &&
    (test.value === "avoid-page" || test.value === "avoid-region")
  )
    return keyword("avoid");
  // `keep-all` breaks Latin words as `normal` does; `break-all` splits the unbroken label.
  if (property === "wordBreak" && test.kind === "keyword" && test.value === "keep-all")
    return keyword("break-all");
  if (property === "wordBreak" && test.kind === "keyword" && test.value === "auto-phrase")
    return keyword("normal");
  // A token cell renders its resolved value, so the control must contrast with that
  // resolution instead of vacuously repeating the representative value.
  if (test.kind === "token") return differentValue(property, test.resolved, accepted);
  if (property === "gridColumnMinimum")
    return test.kind === "keyword" ? length(70) : keyword("single");
  if (test.kind === "length") return length(Number(test.value) + 13, test.unit);
  if (test.kind === "clamp") {
    return { kind: "clamp", min: bareLength(4), preferred: bareLength(9), max: bareLength(15) };
  }
  if (test.kind === "number" && (property === "fillOpacity" || property === "strokeOpacity")) {
    // Opacities clamp to [0, 1], so the contrast cannot simply add: it must stay inside
    // the range and still change the painted alpha.
    return number(Number(test.value) > 0.5 ? 0.25 : 1);
  }
  if (test.kind === "number") {
    const integer = new Set([
      "mathDepth",
      "order",
      "zIndex",
      "gridColumnStart",
      "gridColumnEnd",
      "gridColumnSpan",
      "gridRowStart",
      "gridRowEnd",
      "gridRowSpan",
      "columnCount",
      "maxLines",
    ]).has(property);
    return number(Number(test.value) + (integer ? 2 : 1.25));
  }
  if (test.kind === "color") return color("#ff00aa");
  if (test.kind === "fontFeatures") {
    return {
      kind: "fontFeatures",
      settings: [
        { tag: "kern", value: 1 },
        { tag: "liga", value: 0 },
      ],
    };
  }
  if (test.kind === "fontVariationAxes") {
    return {
      kind: "fontVariationAxes",
      axes: [
        { tag: "opsz", value: 30, origin: "optical-sizing" },
        { tag: "wght", value: 300, origin: "font-matching" },
      ],
    };
  }
  if (test.kind === "tracks") return { kind: "tracks", tracks: [bareLength(18), bareLength(22)] };
  if (test.kind === "gridAreas") {
    return {
      kind: "gridAreas",
      rows: [
        ["rail", null],
        [null, "foot"],
      ],
    };
  }
  if (test.kind === "gridLine") return { kind: "gridLine", name: "foot" };
  if (property === "gridTemplateAreas") {
    return {
      kind: "gridAreas",
      rows: [
        [null, "rail"],
        ["foot", null],
      ],
    };
  }
  // Half an inversion changes every colour, and no test list holds it.
  if (test.kind === "filters")
    return { kind: "filters", operations: [{ kind: "invert", amount: 0.5 }] };
  if (test.kind === "transforms") {
    return { kind: "transforms", operations: [{ rotate: { degrees: -10 } }] };
  }
  if (test.kind === "clipShape") {
    // The control must visibly differ from every tested shape. A full inset(50%) hides
    // the target; a 2px inset keeps it visible for the cell that tests the hidden case.
    const hidden = clipShapeCellValue("inset");
    const testShape = test.clips?.[0]?.shape ?? {};
    if (testShape.inset) {
      const edges = [testShape.inset.top, testShape.inset.right];
      if (edges.every((edge) => edge?.unit === "percent" && edge?.value === 50)) {
        return clip({
          inset: {
            top: { value: 2, unit: "px" },
            right: { value: 2, unit: "px" },
            bottom: { value: 2, unit: "px" },
            left: { value: 2, unit: "px" },
          },
        });
      }
    }
    return hidden;
  }
  if (test.kind === "borderSpacing") {
    return {
      kind: "borderSpacing",
      horizontal: { kind: "dimension", value: 14, unit: "px" },
      vertical: { kind: "dimension", value: 10, unit: "px" },
    };
  }
  if (test.kind === "fillLayers") {
    return {
      kind: "fillLayers",
      layers: [{ paint: { kind: "solid", color: "#ff00aa" } }],
    };
  }
  if (test.kind === "scrollbarColor") {
    return {
      kind: "scrollbarColor",
      thumb: "#ff00aa",
      track: "#00aa66",
    };
  }
  if (test.kind === "position") {
    const percentageContrast =
      Number(test.x?.alignment) === 0.25 &&
      Number(test.y?.alignment) === 0.75 &&
      !test.x?.offset &&
      !test.y?.offset;
    return positionCellValue(percentageContrast ? "keyword" : "percentage");
  }
  if (test.kind === "keyword") {
    const other = accepted?.keywords.find((entry) => entry !== test.value && entry !== "inherit");
    if (other) return keyword(other);
    return property === "fontFamily" || property === "boxShadow"
      ? keyword("sans-serif")
      : representativeValue(property);
  }
  return representativeValue(property);
}

function findTarget(node: SceneNode): SceneNode | undefined {
  if (node.target) return node;
  for (const child of sceneChildren(node)) {
    const found = findTarget(child);
    if (found) return found;
  }
  return undefined;
}

function findParentOfTarget(node: SceneNode): SceneNode | undefined {
  for (const child of sceneChildren(node)) {
    if (child.target) return node;
    const found = findParentOfTarget(child);
    if (found) return found;
  }
  return undefined;
}

const FLEX_CONTAINER = new Set([
  "direction",
  "alignItems",
  "justifyContent",
  "justifyItems",
  "alignContent",
  "wrap",
  "rowGap",
  "columnGap",
  "gap",
]);
const FLEX_CHILD = new Set(["order", "grow", "shrink", "flexBasis", "alignSelf"]);
const IMPLICIT_GRID = new Set(["gridAutoFlow", "gridAutoColumns", "gridAutoRows"]);
const GRID_CONTAINER = new Set([
  "gridColumnMinimum",
  "gridTemplateColumns",
  "gridTemplateRows",
  "gridTemplateAreas",
]);
const GRID_CHILD = new Set([
  "gridColumnStart",
  "gridColumnEnd",
  "gridColumnSpan",
  "gridRowStart",
  "gridRowEnd",
  "gridRowSpan",
  "justifySelf",
]);
const OVERFLOW = new Set(["overflowX", "overflowY"]);
const POSITION = new Set(["position", "top", "right", "bottom", "left", "zIndex"]);
const DECORATION_DETAIL_PROPERTIES = new Set([
  "textDecorationColor",
  "textDecorationStyle",
  "textDecorationThickness",
  "textUnderlineOffset",
  "textUnderlinePosition",
  "textDecorationSkipInk",
]);

const TEXT = new Set([
  "fontFamily",
  "fontSize",
  "fontWeight",
  "fontStyle",
  "lineHeight",
  "letterSpacing",
  "textAlign",
  "textDecorationLine",
  "textDecorationColor",
  "textDecorationStyle",
  "textDecorationThickness",
  "textUnderlineOffset",
  "textUnderlinePosition",
  "textDecorationSkipInk",
  "textTransform",
  "whiteSpace",
  "fontOpticalSize",
  "fontFeatures",
  "fontVariationAxes",
  "lineSpacing",
]);
const TABLE = new Set(["borderCollapse", "tableLayout", "borderSpacing"]);
const TABLE_CELL = new Set(["verticalAlign"]);
const MULTICOL_CONTAINER = new Set(["columnCount", "columnWidth", "columnFill"]);
const MULTICOL_CHILD = new Set(["columnSpan", "breakInside"]);

/**
 * A small box between two words of a line 40px high, in the box test font, whose ascent
 * and descent at 20px are 18px and 2px.
 */
function inlineBoxScene(): SceneNode {
  const word = (id: string, text: string): SceneNode => ({ id, tag: "span", text });
  return {
    id: "root",
    tag: "div",
    style: [
      decl("width", length(160)),
      decl("height", length(100)),
      decl("color", color("#111111")),
    ],
    fonts: [cellFont("cell-boxes.ttf", "DuiCellBoxes")],
    children: [
      {
        id: "line",
        tag: "div",
        style: [
          decl("fontFamily", keyword("DuiCellBoxes")),
          decl("fontSize", length(20)),
          decl("lineHeight", length(40)),
          decl("background", color("#eeeeee")),
        ],
        children: [
          word("before", "Ag "),
          {
            id: "target",
            tag: "div",
            target: true,
            style: [
              decl("display", keyword("inline-block")),
              decl("width", length(20)),
              decl("height", length(10)),
              decl("background", color("#4080ff")),
            ],
          },
          word("after", " jy"),
        ],
      },
    ],
  };
}

/**
 * A grid of three pixel lanes whose items differ in length along them, so stacking each in
 * the lane that ends first differs from rows or columns across the lanes.
 */
function laneGridScene(down: boolean): SceneNode {
  const lengths = [30, 50, 20, 40, 25];
  const colors = ["#ff0000", "#0000ff", "#008000", "#aa00aa", "#aa5500"];
  const lanes = { kind: "tracks", tracks: [0, 1, 2].map(() => bareLength(down ? 40 : 20)) };
  return {
    id: "root",
    tag: "div",
    style: [decl("width", length(160)), decl("height", length(100))],
    children: [
      {
        id: "grid",
        tag: "div",
        target: true,
        style: [
          decl("display", keyword("grid")),
          decl("width", length(150)),
          decl(down ? "gridTemplateColumns" : "gridTemplateRows", lanes),
          decl("columnGap", length(down ? 10 : 8)),
          decl("rowGap", length(6)),
          decl("paddingTop", length(4)),
          decl("paddingStart", length(3)),
          decl("background", color("#eeeeee")),
        ],
        children: lengths.map((size, index) => ({
          id: `item${index}`,
          tag: "div",
          style: [
            decl(down ? "height" : "width", length(size)),
            decl("background", color(colors[index])),
          ],
        })),
      },
    ],
  };
}

/**
 * A table with room left over and two columns whose cells ask for blocks of different widths
 * and grow by different shares, the widest block of a column in another row than its share.
 */
function growTableScene(): SceneNode {
  const cell = (id: string, block: number, fill: string, grow?: number): SceneNode => ({
    id,
    tag: "td",
    style: [
      decl("borderWidth", length(2)),
      decl("borderStyle", keyword("solid")),
      decl("borderColor", color("#0000ff")),
      decl("paddingStart", length(0)),
      decl("paddingEnd", length(0)),
      decl("background", color("#eeeeee")),
      ...(grow === undefined ? [] : [decl("grow", number(grow))]),
    ],
    children: [
      {
        id: `${id}block`,
        tag: "div",
        style: [
          decl("width", length(block)),
          decl("height", length(16)),
          decl("background", color(fill)),
        ],
      },
    ],
  });
  const spacing = { kind: "dimension", value: 4, unit: "px" };
  return {
    id: "root",
    tag: "div",
    style: [decl("width", length(160)), decl("height", length(100))],
    children: [
      {
        id: "table",
        tag: "table",
        target: true,
        style: [
          decl("width", length(160)),
          decl("borderSpacing", { kind: "borderSpacing", horizontal: spacing, vertical: spacing }),
        ],
        children: [
          {
            id: "first",
            tag: "tr",
            children: [cell("a", 30, "#ff0000", 1), cell("b", 20, "#008000", 3)],
          },
          {
            id: "second",
            tag: "tr",
            children: [cell("c", 10, "#aa00aa"), cell("d", 30, "#aa5500")],
          },
        ],
      },
    ],
  };
}

function sceneFor(property: string, test?: Json): SceneNode {
  if (
    property === "gridAutoFlow" &&
    test?.kind === "keyword" &&
    (test.value === "row-lanes" || test.value === "column-lanes")
  )
    return laneGridScene(test.value === "row-lanes");
  // Alignments of a box in a line of text, not of a table cell.
  if (
    property === "verticalAlign" &&
    test?.kind === "keyword" &&
    (test.value === "text-middle" || test.value === "line-middle")
  )
    return inlineBoxScene();
  const row = cellRow(property);
  if (row) return row.scene();
  if (FLEX_CONTAINER.has(property)) return flexContainerScene();
  if (FLEX_CHILD.has(property)) return flexChildScene();
  // With no explicit tracks, auto-placement creates tracks along the flow axis.
  if (IMPLICIT_GRID.has(property))
    return gridScene(
      property === "gridAutoColumns" ? [decl("gridAutoFlow", keyword("column"))] : [],
    );
  if (GRID_CONTAINER.has(property)) return gridScene();
  if (GRID_CHILD.has(property)) return gridScene([], true);
  if (OVERFLOW.has(property)) return overflowScene();
  if (property === "scrollbarWidth" || property === "scrollbarColor") {
    // An overflowing scroll container: thickness and color changes move or recolor the
    // painted scroll indicators and resize the visible content box.
    return {
      id: "root",
      tag: "div",
      style: [
        decl("width", length(160)),
        decl("height", length(100)),
        decl("background", color("#ffffff")),
      ],
      children: [
        {
          id: "target",
          tag: "div",
          target: true,
          style: [
            decl("width", length(70)),
            decl("height", length(60)),
            decl("background", color("#dddddd")),
            decl("overflowX", keyword("scroll")),
            decl("overflowY", keyword("scroll")),
          ],
          children: [
            {
              id: "wide",
              tag: "div",
              style: [
                decl("width", length(130)),
                decl("height", length(110)),
                decl("background", color("#0080ff")),
              ],
            },
          ],
        },
      ],
    };
  }
  if (property === "scrollbarGutter") {
    // A scroll container whose content never overflows: only a stable gutter reserves
    // inline space, and the bright child's width and offset show it.
    return {
      id: "root",
      tag: "div",
      style: [
        decl("width", length(160)),
        decl("height", length(100)),
        decl("background", color("#ffffff")),
      ],
      children: [
        {
          id: "target",
          tag: "div",
          target: true,
          style: [
            decl("width", length(80)),
            decl("height", length(60)),
            decl("background", color("#dddddd")),
            decl("overflowX", keyword("auto")),
            decl("overflowY", keyword("auto")),
          ],
          children: [
            {
              id: "fill",
              tag: "div",
              style: [
                decl("width", length(100, "percent")),
                decl("height", length(20)),
                decl("background", color("#0080ff")),
              ],
            },
          ],
        },
      ],
    };
  }
  if (POSITION.has(property)) return positionScene();
  if (DECORATION_DETAIL_PROPERTIES.has(property)) {
    return textScene([decl("textDecorationLine", keyword("underline"))]);
  }
  // A font with an optical size axis and known font-relative lengths (cell-optical.ttf).
  if (property === "fontOpticalSize")
    return {
      ...textScene([decl("fontFamily", keyword("DuiCellOptical")), decl("lineHeight", length(30))]),
      fonts: [cellFont("cell-optical.ttf", "DuiCellOptical")],
    };
  if (TEXT.has(property)) return textScene();
  if (property === "tableLayout" && test?.kind === "keyword" && test.value === "grow")
    return growTableScene();
  if (property === "tableLayout") {
    const scene = tableScene();
    const table = scene.children?.[0];
    table?.style?.push(decl("width", length(120)));
    const other = table?.children?.[0]?.children?.[1];
    if (other) {
      other.text = "LongUnbrokenAutomaticContent";
      other.style = (other.style ?? []).filter((entry) => entry.property !== "width");
    }
    return scene;
  }
  if (TABLE.has(property)) return tableScene();
  if (TABLE_CELL.has(property)) return tableScene([], true);
  if (property === "columnFill") return multicolScene(false, [decl("columnCount", number(2))]);
  if (MULTICOL_CONTAINER.has(property)) return multicolScene();
  if (property === "breakInside") return multicolScene(true, [], true);
  if (MULTICOL_CHILD.has(property)) return multicolScene(true);
  if (property === "backgroundClip")
    return boxScene({
      // Both the padding and the area behind the border must be visible.
      targetStyle: [
        decl("borderWidth", length(6)),
        decl("borderColor", color("#00000000")),
        decl("paddingTop", length(8)),
        decl("paddingStart", length(8)),
      ],
    });
  if (property === "fillPaint" || property === "fillOpacity") return svgPaintScene("fill");
  if (property === "strokePaint" || property === "strokeWidth" || property === "strokeOpacity")
    return svgPaintScene("stroke");
  if (property === "strokeLineCap") return svgPaintScene("cap");
  if (property === "strokeLineJoin" || property === "strokeMiterlimit")
    return svgPaintScene("join");
  if (property === "strokeDashArray" || property === "strokeDashOffset")
    return svgPaintScene("dash");
  if (property === "display") return boxScene({ child: true });
  if (property.startsWith("margin")) {
    return boxScene({ parentStyle: [decl("overflowY", keyword("hidden"))], child: true });
  }
  if (property === "overflowWrap") return textScene([], "UnbrokenIdentifier");
  if (property === "tabSize") {
    // Tab characters only move under preserved whitespace, so the scene needs both.
    return textScene([decl("whiteSpace", keyword("pre"))], "A\tB\nCC\tD");
  }
  // Japanese phrases: six characters fill a line, so `normal` breaks inside 中野 while
  // `auto-phrase` breaks before it (CSS Text 4 §5.2).
  if (property === "wordBreak" && test?.kind === "keyword" && test.value === "auto-phrase")
    return {
      ...textScene(
        [decl("contentLanguage", keyword('"ja"')), decl("fontFamily", keyword("DuiCellPhrase"))],
        "私の名前は中野です",
      ),
      fonts: [cellFont("cell-phrase.ttf", "DuiCellPhrase")],
    };
  if (property === "wordBreak") return textScene([], "LongUnbrokenLabel");
  if (property === "inlineTruncation") {
    return textScene(
      [
        decl("width", length(72)),
        decl("overflowX", keyword("hidden")),
        decl("whiteSpace", keyword("nowrap")),
      ],
      "Inline truncation fixture text",
    );
  }
  if (property === "listStyleType" || property === "listStylePosition") return listScene();
  // Line clamping needs a block container, clipped block-axis overflow and enough text
  // to wrap past the clamp point at 120px. The container is a clamp-ready block too
  // (`blockEllipsis` is inherited from it), so an `inherit` cell's parent value lands on a
  // block container the legacy clamp can draw.
  if (property === "maxLines" || property === "blockEllipsis") {
    const scene = textScene(
      [
        decl("display", keyword("block")),
        decl("overflowY", keyword("hidden")),
        ...(property === "blockEllipsis" ? [decl("maxLines", number(1))] : []),
      ],
      "Ag jy Moon lines wrap past the clamp point",
    );
    scene.style = [
      ...(scene.style ?? []),
      decl("display", keyword("block")),
      ...(property === "maxLines" ? [decl("blockEllipsis", keyword("ellipsis"))] : []),
    ];
    return scene;
  }
  if (property === "writingDirection") {
    return textScene([decl("paddingStart", length(12)), decl("textAlign", keyword("start"))]);
  }
  if (property === "boxSizing") {
    return boxScene({
      targetStyle: [decl("paddingStart", length(10)), decl("borderWidth", length(5))],
    });
  }
  // The backdrop is stripes of two colours, and the target lets most of it through: a
  // blur shows at the stripes' edges, and a filter of the colours on all of it.
  if (property === "backdropBlur") {
    const stripe = (color: string, start: number, end: number) => ({
      color,
      start: bareLength(start),
      end: bareLength(end),
    });
    return boxScene({
      parentStyle: [
        decl("fillLayers", {
          kind: "fillLayers",
          layers: [
            {
              paint: {
                kind: "linearGradient",
                angle: 90,
                repeating: true,
                stops: [stripe("#d04020", 0, 12), stripe("#2060d0", 12, 24)],
              },
            },
          ],
        }),
      ],
      targetStyle: [decl("background", color("#ffffff33"))],
      child: true,
    });
  }
  if (
    property === "isolation" ||
    property === "transform" ||
    property === "transformOriginX" ||
    property === "transformOriginY"
  ) {
    return boxScene({ child: true });
  }
  // Outlines draw outside the border edge (CSS Basic User Interface 4 §3.1), so the
  // target needs slack on every side inside the clipped stage. Width, color and offset
  // cells are invisible without a line style, which the scene therefore carries; style
  // cells rely on the initial medium thickness both renderers share.
  if (property === "outlineWidth" || property === "outlineColor" || property === "outlineOffset") {
    return boxScene({
      parentStyle: [decl("paddingTop", length(28)), decl("paddingStart", length(28))],
      targetStyle: [decl("outlineStyle", keyword("solid"))],
    });
  }
  if (property === "outlineStyle") {
    return boxScene({
      parentStyle: [decl("paddingTop", length(28)), decl("paddingStart", length(28))],
    });
  }
  if (property === "replacedContentFit") return replacedContentScene();
  // Positions are only visible when the concrete object differs from the content box.
  // `contain` leaves vertical free space for the landscape source and horizontal free
  // space for the portrait source, so the pair covers both axes.
  if (property === "replacedContentPosition") return replacedContentScene("contain");
  return boxScene({ child: true });
}

function tokenFor(value: Json): Json[] {
  return [
    {
      id: "src/Fixture.tsx#cellToken",
      name: "cellToken",
      group: "other",
      value,
    },
  ];
}

function mappingFor(property: string): string {
  const custom: Record<string, string> = {
    direction:
      "adapter maps row/column/row-reverse/column-reverse to flex direction and overlay to a single-cell grid",
    gridColumnMinimum:
      "adapter expands the neutral auto-fit minimum or single track to grid-template-columns",
    dotRadius: "adapter composes the neutral dot pattern as a radial-gradient tile",
    dotColor: "adapter composes the neutral dot pattern as a radial-gradient tile",
    tileWidth: "adapter composes the neutral dot pattern as a radial-gradient tile",
    tileHeight: "adapter composes the neutral dot pattern as a radial-gradient tile",
    shadowX:
      "adapter composes the five neutral shadow fields into one CSS box-shadow layer when boxShadow is absent",
    shadowY:
      "adapter composes the five neutral shadow fields into one CSS box-shadow layer when boxShadow is absent",
    shadowBlur:
      "adapter composes the five neutral shadow fields into one CSS box-shadow layer when boxShadow is absent",
    shadowSpread:
      "adapter composes the five neutral shadow fields into one CSS box-shadow layer when boxShadow is absent",
    shadowColor:
      "adapter composes the five neutral shadow fields into one CSS box-shadow layer when boxShadow is absent",
    writingDirection: "adapter maps the neutral writing direction to the CSS direction property",
    listStyleType:
      "adapter draws the expanded marker content and counter identity as a ::marker; cyclic symbolic identities use the browser's UA-chosen symbolic geometry rather than the source declaration",
    listStylePosition:
      "adapter positions the expanded ::marker inside or outside from marker evidence rather than passing through the source declaration",
    columnCount:
      "adapter manually places proven whole block children in multi-column containers and leaves fragmentation unresolved",
    columnWidth:
      "adapter manually places proven whole block children in multi-column containers and leaves fragmentation unresolved",
    columnFill:
      "adapter manually places proven whole block children in multi-column containers and leaves fragmentation unresolved",
    columnSpan:
      "adapter exposes column spanning on children; span-all fragmentation stays explicitly unresolved",
    breakInside:
      "adapter uses break avoidance as evidence that a multicol child is whole; breakable content stays explicitly unresolved",
    maxLines:
      "adapter draws maxLines with the legacy vertical -webkit-box clamp (CSS Overflow 4 §webkit-line-clamp) and clips block-axis overflow",
    blockEllipsis:
      "adapter draws an ellipsis with the legacy clamp, and a clamp without one with a block size of `maxLines` lines",
    inlineTruncation: "adapter maps the neutral inline truncation mode to CSS text-overflow",
    lineSpacing:
      "adapter implements extra line spacing in addition to lineHeight when CSS has no separate property",
    transform:
      "adapter emits transform operations in reverse CSS order so the model order is the visible operation order",
    clipShape:
      "adapter serializes the neutral clip shape back to the CSS clip-path basic shape it means; a multi-shape intersection is reported unsupported instead of drawn unclipped",
    fillPaint:
      "adapter writes the model fill paint as the CSS fill property; markup presentation attributes never reach the reconstructed element",
    strokePaint:
      "adapter writes the model stroke paint as the CSS stroke property; markup presentation attributes never reach the reconstructed element",
    strokeDashArray:
      "adapter serializes the neutral dash pattern as the space-separated CSS stroke-dasharray list it means",
    replacedContentFit:
      "adapter serializes the neutral replaced-content fit to object-fit only when the natural dimensions needed by the fit are proven; otherwise the fit is unresolved",
    replacedContentPosition:
      "adapter serializes the neutral two-axis replaced-content position to object-position after the fit is proven",
  };
  return (
    custom[property] ??
    cellRow(property)?.mapping ??
    `CSS property mapping implemented by adapters/render-web/src/browser/ for ${property}`
  );
}

function assertions(property: string, cell: Cell): Json[] {
  const checks: Json[] = [
    { type: "regionEqual", target: TARGET_STAGE, reference: REFERENCE_STAGE, tolerance: 2 },
  ];
  if (
    property === "backgroundClip" ||
    property === "overflowWrap" ||
    property === "scrollbarWidth" ||
    property === "scrollbarColor" ||
    property === "scrollbarGutter" ||
    property === "tableLayout" ||
    property === "borderSpacing" ||
    property === "replacedContentFit" ||
    property === "replacedContentPosition" ||
    IMPLICIT_GRID.has(property) ||
    // A table row is proved only where its value changes what Chrome paints.
    cellRow(property)
  ) {
    checks.push({ type: "regionsDiffer", reference: REFERENCE_STAGE, baseline: BASELINE_STAGE });
  }
  checks.push(...replacedPixelAssertions(property, cell));
  return checks;
}

function buildStyleCell(
  cell: Cell,
  acceptance: Map<string, PropertyAcceptance>,
): { model: Json; spec: Json } | undefined {
  if (!cell.property || !cell.value || cell.value.kind === "unresolved") return undefined;
  const property = cell.property;
  const test = valueForCell(cell);
  const scene = sceneFor(property, test);
  const target = findTarget(scene);
  if (!target) throw new Error(`no target for ${cell.id}`);
  if (property === "clipShape" && cell.value.kind === "clipShape") {
    if (cell.value.shape === "rect") {
      // The legacy visually hidden pattern is an absolutely positioned 1px box.
      target.style = [
        ...(target.style ?? []).filter(
          (entry) => entry.property !== "width" && entry.property !== "height",
        ),
        decl("width", length(1)),
        decl("height", length(1)),
        decl("position", keyword("absolute")),
      ];
    }
    if (cell.value.shape === "box") {
      // A bare geometry box clips with the corner shaping the element's own
      // border radius gives that box, so the scene needs a radius to show it.
      target.style = [...(target.style ?? []), decl("borderRadius", length(10))];
    }
  }
  if (property === "gridTemplateAreas") {
    target.style = [
      ...(target.style ?? []),
      decl("gridTemplateColumns", { kind: "tracks", tracks: [{ fr: 1 }, bareLength(32)] }),
      decl("gridTemplateRows", { kind: "tracks", tracks: [{ fr: 1 }, bareLength(24)] }),
    ];
    const firstChild = target.children?.[0];
    if (firstChild) {
      const rail = { kind: "gridLine", name: "rail" };
      firstChild.style = [
        ...(firstChild.style ?? []),
        decl("gridRowStart", rail),
        decl("gridRowEnd", rail),
        decl("gridColumnStart", rail),
        decl("gridColumnEnd", rail),
      ];
    }
  }
  if (GRID_CHILD.has(property) && cell.value.kind === "gridLine") {
    const grid = scene.children?.[0];
    if (grid) {
      grid.style = [
        ...(grid.style ?? []),
        decl("gridTemplateColumns", { kind: "tracks", tracks: [{ fr: 1 }, bareLength(36)] }),
        decl("gridTemplateRows", { kind: "tracks", tracks: [{ fr: 1 }, bareLength(24)] }),
        decl("gridTemplateAreas", {
          kind: "gridAreas",
          rows: [
            [null, "rail"],
            ["foot", null],
          ],
        }),
      ];
    }
  }
  const contrast = differentValue(property, test, acceptance.get(property));
  target.style = [...(target.style ?? []), decl(property, contrast)];
  const copyContrast = (node: SceneNode): void => {
    for (const child of sceneChildren(node)) {
      if (child.cellTarget) child.style = [...(child.style ?? []), decl(property, contrast)];
      copyContrast(child);
    }
  };
  copyContrast(scene);
  if (cell.value.kind === "inherit") {
    const parent = findParentOfTarget(scene);
    if (!parent) throw new Error(`no inherit parent for ${cell.id}`);
    parent.style = [...(parent.style ?? []), decl(property, representativeValue(property))];
  }
  const tokens = cell.value.kind === "token" ? tokenFor(representativeValue(property)) : [];
  const input =
    property === "replacedContentFit" || property === "replacedContentPosition"
      ? { assetBaseUrl: "https://fixture.invalid/" }
      : (cellRow(property)?.input ?? {});
  const prepared = prepareScene(scene, decl(property, test), tokens, input);
  const views = VIEWS.map((view) => {
    const artifacts = sceneArtifacts(prepared, view);
    return {
      width: view.width,
      height: view.height,
      targetStage: TARGET_STAGE,
      referenceStage: REFERENCE_STAGE,
      baselineStage: BASELINE_STAGE,
      input: prepared.input,
      referenceHtml: artifacts.referenceHtml,
      baselineHtml: artifacts.baselineHtml,
      actions: [],
      assertions: assertions(property, cell).filter(
        (assertion) =>
          !(
            property === "borderSpacing" &&
            cell.value?.kind === "inherit" &&
            assertion.type === "regionsDiffer"
          ),
      ),
    };
  });
  // The control must visibly differ, even when both renderers ignore the same property.
  if (property === "wordBreak") {
    for (const view of views) {
      view.assertions.push({
        type: "regionsDiffer",
        reference: REFERENCE_STAGE,
        baseline: BASELINE_STAGE,
      });
    }
  }
  const first = sceneArtifacts(prepared, VIEWS[0]);
  // Scroll-indicator effects are invisible in the default capture browser: it hides
  // scrollbars, which also zeroes every classic gutter. These cells capture in a browser
  // launched with classic scrollbars instead, where the modeled values paint and reserve
  // gutter space exactly as the reference CSS does.
  const classicScrollbars =
    property === "scrollbarWidth" ||
    property === "scrollbarColor" ||
    property === "scrollbarGutter" ||
    cellRow(property)?.classicScrollbars === true;
  const stagesInTurn = cellRow(property)?.stagesInTurn === true || STAGES_IN_TURN.has(property);
  const referenceGeometry = replacedReferenceGeometry(property, cell);
  return {
    model: first.model,
    spec: {
      cell: cell.id,
      input: prepared.input,
      ...(referenceGeometry ? { referenceGeometry } : {}),
      views,
      ...(classicScrollbars || stagesInTurn
        ? {
            capture: {
              ...(classicScrollbars ? { scrollbarType: "classic" } : {}),
              ...(stagesInTurn ? { stagesInTurn } : {}),
            },
          }
        : {}),
    },
  };
}

function chromeVersion(): string {
  try {
    return execFileSync(chromeExecutable(), ["--version"], { encoding: "utf8" })
      .trim()
      .replace(/^Google Chrome /, "");
  } catch {
    return "unknown";
  }
}

function environment(): string {
  const arch = execFileSync("uname", ["-m"], { encoding: "utf8" }).trim();
  const platform =
    process.platform === "darwin"
      ? `macOS ${execFileSync("sw_vers", ["-productVersion"], { encoding: "utf8" }).trim()}`
      : `${execFileSync("uname", ["-s"], { encoding: "utf8" }).trim()} ${execFileSync("uname", ["-r"], { encoding: "utf8" }).trim()}`;
  return `${platform} ${arch}; Chrome headless PNG capture at device scale factor 1; fixture font scale ${1.5}; viewports 390x844 and 1440x920`;
}

function sourceModelCommit(): string {
  for (const ref of ["origin/main", "HEAD"]) {
    try {
      return execFileSync("git", ["rev-parse", ref], {
        cwd: repoRoot,
        encoding: "utf8",
      }).trim();
    } catch {
      continue;
    }
  }
  throw new Error("unable to resolve git commit for sourceModelCommit");
}

/** Why a cell is unsupported, if it is, and whether it gets no fixture at all. */
function cellClassifier(acceptance: Map<string, PropertyAcceptance>): {
  unsupportedReason: (cell: Cell) => string | undefined;
  skipsFixture: (cell: Cell) => boolean;
} {
  const isInvalidInherit = (cell: Cell): boolean =>
    cell.value?.kind === "inherit" && !acceptance.get(cell.property ?? "")?.inherit;
  // The web adapter does not emit list-style-image yet, so its cells report
  // not-implemented instead of drawing fixtures the renderer ignores.
  const unimplementedProperties = new Set(["colorScheme", "listStyleImage"]);
  const isUnimplementedStyle = (cell: Cell): boolean =>
    cell.group === "style" &&
    cell.value?.kind !== "unresolved" &&
    unimplementedProperties.has(cell.property ?? "");
  const multicolWithoutOfficialProof = new Set(["style.columnFill=balance-all"]);
  // Properties without a CSS counterpart or a visible drawing (src/cell-rows/without-proof.ts).
  const isWithoutProof = (cell: Cell): boolean =>
    cell.group === "style" &&
    cell.value?.kind !== "unresolved" &&
    withoutProofReason(cell.property ?? "") !== undefined;
  // Properties whose tables are still to be written (src/cell-rows/pending.ts).
  const isPending = (cell: Cell): boolean =>
    cell.group === "style" &&
    cell.value?.kind !== "unresolved" &&
    isPendingRow(cell.property ?? "");
  const unsupportedReason = (cell: Cell): string | undefined => {
    if (isWithoutProof(cell)) return "no-official-renderer-proof";
    if (isPending(cell)) return "not-implemented";
    if (cell.id === "style.borderWidth=length:percent") return "assertion-failed";
    if (findingReason(cell.id)) return "assertion-failed";
    if (multicolWithoutOfficialProof.has(cell.id)) return "no-official-renderer-proof";
    if (isInvalidInherit(cell)) return "no-official-renderer-proof";
    if (isUnimplementedStyle(cell)) return "not-implemented";
    if (cell.value?.kind === "unresolved") return "placeholder-only";
    return undefined;
  };
  const skipsFixture = (cell: Cell): boolean =>
    isInvalidInherit(cell) ||
    isUnimplementedStyle(cell) ||
    isWithoutProof(cell) ||
    isPending(cell) ||
    multicolWithoutOfficialProof.has(cell.id);
  return { unsupportedReason, skipsFixture };
}

function main(): void {
  const refreshMetadata = process.argv.includes("--refresh-metadata");
  const derived = deriveCells();
  const fixtures = new FixtureWriter();
  const rows: Json[] = [];
  let generated = 0;
  const { unsupportedReason, skipsFixture } = cellClassifier(derived.acceptance);
  for (const cell of derived.cells) {
    const reason = unsupportedReason(cell);
    const skipFixture = skipsFixture(cell);
    const styleBuilt =
      !skipFixture && cell.group === "style" ? buildStyleCell(cell, derived.acceptance) : undefined;
    const specialBuilt = styleBuilt || skipFixture ? undefined : buildSpecialCell(cell);
    const built = styleBuilt ?? specialBuilt;
    if (!built) {
      rows.push({
        cell: cell.id,
        status: "unsupported",
        reason: reason ?? "not-implemented",
      });
      continue;
    }
    const fixture = fixtures.write(cell.id, { model: built.model, spec: built.spec });
    const proof = {
      mapping: styleBuilt ? mappingFor(cell.property ?? cell.id) : specialBuilt?.mapping,
      fixture,
      check: `npm --prefix adapters/render-web run check -- --cell ${cell.id}`,
    };
    rows.push(
      reason
        ? { cell: cell.id, status: "unsupported", reason, ...proof }
        : { cell: cell.id, status: "supported", ...proof },
    );
    generated += 1;
  }
  fixtures.finish();
  const columnPath = resolve(repoRoot, "rules/render/web.json");
  const existing =
    !refreshMetadata && existsSync(columnPath)
      ? (JSON.parse(readFileSync(columnPath, "utf8")) as Json)
      : undefined;
  const renderer = existing?.renderer ?? {
    name: "Google Chrome",
    version: chromeVersion(),
    environment: environment(),
  };
  const commit =
    typeof existing?.sourceModelCommit === "string"
      ? existing.sourceModelCommit
      : sourceModelCommit();
  const column = {
    schemaVersion: 1,
    platform: "web",
    renderer,
    sourceModelCommit: commit,
    cells: rows,
  };
  mkdirSync(resolve(repoRoot, "rules/render"), { recursive: true });
  writeFileSync(columnPath, `${JSON.stringify(column, null, 2)}\n`);
  console.log(
    JSON.stringify({
      cells: derived.cells.length,
      generated,
      unsupported: rows.filter((row) => row.status === "unsupported").length,
    }),
  );
}

main();
