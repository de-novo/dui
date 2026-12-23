import type { Json } from "./cells.js";
import { cellRow } from "./cell-rows/index.js";
import { gradientCss } from "./gradient-css.js";

export type SceneDecl = {
  property: string;
  value: Json;
  when?: Json;
  source?: string;
  /** The declaration is one of the browser's own style sheet. */
  userAgent?: true;
};

export type SceneNode = {
  id: string;
  tag?: string;
  role?: string;
  text?: string;
  props?: Record<string, unknown>;
  drawing?: Json;
  style?: SceneDecl[];
  children?: SceneNode[];
  /** `before`, `after`, `firstLetter` or `firstLine` boxes, as extraction writes them. */
  generatedBoxes?: Record<string, SceneNode>;
  target?: boolean;
  cellTarget?: boolean;
  symbol?: Json;
  /** On the root: the test fonts of fixtures/cell-fonts the scene draws with. */
  fonts?: CellFont[];
};

/** A test font of the cells, with its bytes (src/cell-fonts.ts). */
export type CellFont = {
  family: string;
  path: string;
  sha256: string;
  bytes: number;
  base64: string;
};

/**
 * The ascent and descent, in ems, of the test fonts of scripts/generate-cell-fonts.py, for
 * references that place a box by the font's metrics.
 */
const CELL_FONT_METRICS: Record<string, { ascent: number; descent: number }> = {
  DuiCellBoxes: { ascent: 0.9, descent: 0.1 },
};

/**
 * The font-relative lengths, in ems, of the test fonts of scripts/generate-cell-fonts.py:
 * the advance of `0` (`ch`) and of 水 (`ic`), the x-height (`ex`) and the cap height (`cap`).
 */
const CELL_FONT_LENGTHS: Record<string, Record<string, number>> = {
  DuiCellOptical: { em: 1, ch: 0.6, ic: 1, ex: 0.5, cap: 0.7 },
};

/**
 * The optical size of a length as a number the reference writes in `font-variation-settings`.
 * Font units are stated from the element's test font and declared font size, `lh` from its
 * declared line height, and a percentage is of the font size. Root, viewport and absolute
 * units are left to the browser as `calc(length / 1px)`, which resolves them alike on the
 * element and on its parent. A clamp is the clamp of its three lengths.
 */
function opticalSizeNumber(value: Json, values: Record<string, Json>, view: View): string {
  if (value.kind === "clamp")
    return `clamp(${[value.min, value.preferred, value.max].map((length) => opticalSizeNumber({ kind: "length", ...length }, values, view)).join(", ")})`;
  const px = (property: string) => {
    const own = values[property];
    if (own?.kind !== "length" || own.unit !== "px")
      throw new Error(`optical size references need a pixel ${property}`);
    return Number(own.value);
  };
  const amount = Number(value.value);
  const unit = String(value.unit);
  const font = CELL_FONT_LENGTHS[String(keywordOf(values.fontFamily))];
  if (font?.[unit] !== undefined) return String(amount * font[unit] * px("fontSize"));
  if (["em", "ex", "ch", "cap", "ic"].includes(unit))
    throw new Error("optical size references need a test font of known lengths");
  if (unit === "lh") return String(amount * px("lineHeight"));
  if (unit === "percent") return String((amount / 100) * px("fontSize"));
  return `calc(${lengthCss(value, view)} / 1px)`;
}

/**
 * Android `PlaceholderSpan` alignments of a box without lines of its own, whose baseline is
 * its bottom edge. `text-middle`: its middle at the middle of the ascent and descent of the
 * text's font, raised from the baseline by half their difference. `line-middle`: its middle
 * at that of a line as high as the line height, which the box does not reach past.
 */
function middleAlignCss(keyword: string, values: Record<string, Json>): string[] {
  const px = (property: string) =>
    values[property]?.kind === "length" && values[property].unit === "px"
      ? Number(values[property].value)
      : Number.NaN;
  const height = px("height");
  if (keyword === "line-middle")
    return ["vertical-align: top", `margin-top: ${(px("lineHeight") - height) / 2}px`];
  const metrics = CELL_FONT_METRICS[String(keywordOf(values.fontFamily))];
  if (!metrics) return [];
  const size = px("fontSize");
  const raise = ((metrics.ascent - metrics.descent) * size) / 2 - height / 2;
  return [`vertical-align: ${raise}px`];
}

/** The family the reference gives a test font, so it draws with a face of its own. */
const referenceFamily = (family: string) => `${family}Reference`;

export type View = { width: number; height: number };
export const VIEWS: View[] = [
  { width: 390, height: 844 },
  { width: 1440, height: 920 },
];

export const FONT_SCALE = 1.5;
export const STAGE_WIDTH = 180;
export const STAGE_HEIGHT = 120;
export const TARGET_STAGE = {
  x: 0,
  y: 0,
  width: STAGE_WIDTH,
  height: STAGE_HEIGHT,
};
export const REFERENCE_STAGE = {
  x: 0,
  y: 128,
  width: STAGE_WIDTH,
  height: STAGE_HEIGHT,
};
export const BASELINE_STAGE = {
  x: 0,
  y: 256,
  width: STAGE_WIDTH,
  height: STAGE_HEIGHT,
};

export const length = (value: number, unit = "px"): Json => ({
  kind: "length",
  value,
  unit,
});
export const number = (value: number): Json => ({ kind: "number", value });
export const color = (value: string): Json => ({ kind: "color", value });
export const keyword = (value: string): Json => ({ kind: "keyword", value });
export const decl = (property: string, value: Json, when?: Json): SceneDecl => ({
  property,
  value,
  when,
});

export const LENGTH_EXAMPLES: Record<string, number> = {
  px: 24,
  rem: 1.5,
  em: 1.2,
  ch: 2,
  ex: 2,
  cap: 2,
  ic: 2,
  lh: 1.5,
  rlh: 1.5,
  percent: 30,
  pt: 18,
  dp: 24,
  vw: 6,
  vh: 3,
  svw: 6,
  svh: 3,
  lvw: 6,
  lvh: 3,
  dvw: 6,
  dvh: 3,
  vmin: 6,
  vmax: 2,
  cqw: 6,
  cqh: 3,
  cqi: 6,
  cqb: 3,
  cqmin: 3,
  cqmax: 6,
  sp: 16,
};

export function htmlEscape(value: string): string {
  return value
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

export function attrEscape(value: string): string {
  return htmlEscape(value).replaceAll("'", "&#39;");
}

export function lengthCss(value: Json, _view: View): string {
  const amount = Number(value.value);
  switch (value.unit) {
    case "percent":
      return `${amount}%`;
    case "dp":
      return `${amount}px`;
    case "sp":
      return `${amount * FONT_SCALE}px`;
    default:
      return `${amount}${value.unit}`;
  }
}

export function lengthExpressionCss(expression: Json | undefined, view: View): string | undefined {
  if (!expression) return undefined;
  switch (expression.kind) {
    case "dimension":
      return lengthCss(expression, view);
    case "number":
      return String(expression.value);
    case "sum": {
      const terms = (expression.terms ?? [])
        .map((term: Json) => lengthExpressionCss(term, view))
        .filter(Boolean);
      return terms.length ? `calc(${terms.join(" + ")})` : undefined;
    }
    case "negate": {
      const inner = lengthExpressionCss(expression.value, view);
      return inner === undefined ? undefined : `calc(-1 * ${inner})`;
    }
    case "product": {
      const factors = (expression.factors ?? [])
        .map((factor: Json) => lengthExpressionCss(factor, view))
        .filter(Boolean);
      return factors.length ? `calc(${factors.join(" * ")})` : undefined;
    }
    case "invert": {
      const inner = lengthExpressionCss(expression.value, view);
      return inner === undefined ? undefined : `calc(1 / ${inner})`;
    }
    case "min":
    case "max": {
      const values = (expression.values ?? [])
        .map((value: Json) => lengthExpressionCss(value, view))
        .filter(Boolean);
      return values.length ? `${expression.kind}(${values.join(", ")})` : undefined;
    }
    case "clamp": {
      const min = lengthExpressionCss(expression.min, view);
      const preferred = lengthExpressionCss(expression.preferred, view);
      const max = lengthExpressionCss(expression.max, view);
      return min && preferred && max ? `clamp(${min}, ${preferred}, ${max})` : undefined;
    }
    default:
      return undefined;
  }
}

export function borderSpacingCss(value: Json | undefined, view: View): string | undefined {
  if (!value || value.kind !== "borderSpacing") return undefined;
  const horizontal = lengthExpressionCss(value.horizontal, view);
  const vertical = lengthExpressionCss(value.vertical, view);
  if (!horizontal || !vertical) return undefined;
  return horizontal === vertical ? horizontal : `${horizontal} ${vertical}`;
}

export function scalarCss(value: Json | undefined, view: View): string | undefined {
  if (!value) return undefined;
  if (value.kind === "length") return lengthCss(value, view);
  if (value.kind === "lengthExpression") return lengthExpressionCss(value.expression, view);
  if (value.kind === "clamp") {
    return `clamp(${lengthCss(value.min, view)}, ${lengthCss(value.preferred, view)}, ${lengthCss(value.max, view)})`;
  }
  if (value.kind === "number") return String(value.value);
  if (value.kind === "color") return String(value.css ?? value.value);
  if (value.kind === "keyword") return value.value;
  return undefined;
}

/**
 * A `filters` list as the Filter Effects 1 functions of the same names (§13), in list order:
 * amounts are fractions, `hueRotate` turns by degrees, and `dropShadow` without a colour is
 * `currentcolor`. `undefined` for a function CSS does not have.
 */
function filtersText(value: Json, view: View): string | undefined {
  const names: Record<string, string> = { hueRotate: "hue-rotate", dropShadow: "drop-shadow" };
  const parts: string[] = [];
  for (const operation of (value.operations ?? []) as Json[]) {
    const name = names[operation.kind] ?? operation.kind;
    if (operation.kind === "blur") parts.push(`blur(${lengthCss(operation.radius, view)})`);
    else if (operation.kind === "hueRotate") parts.push(`${name}(${operation.degrees}deg)`);
    else if (operation.kind === "dropShadow") {
      const lengths = [operation.x, operation.y, operation.blur]
        .filter(Boolean)
        .map((length: Json) => lengthCss(length, view));
      parts.push(`${name}(${[operation.color ?? "currentcolor", ...lengths].join(" ")})`);
    } else if (typeof operation.amount === "number") parts.push(`${name}(${operation.amount})`);
    else return undefined;
  }
  return parts.join(" ") || "none";
}

function keywordOf(value: Json | undefined): string | undefined {
  return value?.kind === "keyword" ? String(value.value) : undefined;
}

function paintCss(value: Json | undefined, view: View): string | undefined {
  if (!value) return undefined;
  if (value.kind === "color") return String(value.css ?? value.value);
  if (value.kind === "keyword") return String(value.value);
  return scalarCss(value, view);
}

function dashArrayCss(value: Json | undefined, view: View): string | undefined {
  if (!value) return undefined;
  if (value.kind === "keyword") return String(value.value);
  if (value.kind !== "dashPattern") return undefined;
  const dashes = (value.dashes ?? []) as Json[];
  if (!dashes.length) return undefined;
  const parts = dashes.map((dash) => lengthCss(dash, view));
  return parts.join(" ");
}

function sizeCss(value: Json | undefined, view: View): string | undefined {
  const keywordValue = keywordOf(value);
  if (keywordValue === "auto") return "auto";
  if (keywordValue === "fill") return "100%";
  if (keywordValue === "fit") return "fit-content";
  return scalarCss(value, view);
}

function gridAreasCss(value: Json | undefined): string | null {
  if (!value) return null;
  if (value.kind === "keyword" && value.value === "none") return "none";
  if (value.kind !== "gridAreas" || !Array.isArray(value.rows) || !value.rows.length) return null;
  return (value.rows as (string | null)[][])
    .map((row) => `"${row.map((cell) => cell ?? ".").join(" ")}"`)
    .join(" ");
}

function gridLineCss(value: Json | undefined): string | null {
  if (!value) return null;
  if (value.kind === "number") return String(value.value);
  if (value.kind !== "gridLine" || typeof value.name !== "string") return null;
  const index = typeof value.index === "number" ? value.index : undefined;
  if (value.span) return index !== undefined ? `span ${index} ${value.name}` : `span ${value.name}`;
  return index !== undefined ? `${index} ${value.name}` : value.name;
}

function isDefiniteGridLine(value: Json | undefined): boolean {
  return value?.kind === "number" || (value?.kind === "gridLine" && !value.span);
}

function trackCss(track: Json | string, view: View): string {
  if (typeof track === "string") return track;
  if (track.fr !== undefined) return `${track.fr}fr`;
  if (track.min !== undefined)
    return `minmax(${trackCss(track.min, view)}, ${trackCss(track.max, view)})`;
  return lengthCss(track, view);
}

function transformCss(value: Json | undefined, view: View): string | undefined {
  if (!value || value.kind !== "transforms") return undefined;
  return [...(value.operations ?? [])]
    .reverse()
    .map((operation: Json) => {
      if (operation.translate) {
        return `translate(${lengthCss(operation.translate.x, view)}, ${lengthCss(operation.translate.y, view)})`;
      }
      if (operation.scale) return `scale(${operation.scale.x}, ${operation.scale.y})`;
      if (operation.rotate) return `rotate(${operation.rotate.degrees}deg)`;
      if (operation.rotate3d) {
        const { x, y, z, degrees } = operation.rotate3d;
        return `rotate3d(${x}, ${y}, ${z}, ${degrees}deg)`;
      }
      return "";
    })
    .filter(Boolean)
    .join(" ");
}

function clipBoxCss(box: string): string {
  return box.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
}

function clipCornersCss(corners: Json, view: View): string {
  const names = ["topLeft", "topRight", "bottomRight", "bottomLeft"];
  const horizontal = names.map((name) => lengthCss(corners[name]?.x ?? {}, view));
  const vertical = names.map((name) => lengthCss(corners[name]?.y ?? {}, view));
  return horizontal.join(" ") === vertical.join(" ")
    ? horizontal.join(" ")
    : `${horizontal.join(" ")} / ${vertical.join(" ")}`;
}

function clipRoundCss(round: Json | undefined, view: View): string {
  return round ? ` round ${clipCornersCss(round, view)}` : "";
}

function clipRadiusCss(radius: Json | string, view: View): string {
  if (typeof radius === "string")
    return radius.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
  return lengthCss(radius, view);
}

function clipCenterCss(center: Json, view: View): string {
  const axis = (value: Json | undefined) => {
    const alignment = Number(value?.alignment ?? 0) * 100;
    const offset = value?.offset ? lengthCss(value.offset, view) : undefined;
    if (!offset) return `${alignment}%`;
    if (alignment === 0) return offset;
    return `calc(${alignment}% + ${offset})`;
  };
  return `at ${axis(center.x)} ${axis(center.y)}`;
}

// The reference stage draws the neutral shape with the CSS basic-shape grammar it
// means, exactly what the adapter under test must reproduce through the model.
function clipShapeShapeCss(shape: Json, view: View): string | undefined {
  if (shape.inset) {
    const edges = [shape.inset.top, shape.inset.right, shape.inset.bottom, shape.inset.left]
      .map((edge: Json) => lengthCss(edge, view))
      .join(" ");
    return `inset(${edges}${clipRoundCss(shape.inset.round, view)})`;
  }
  if (shape.xywh) {
    const rect = shape.xywh;
    const parts = [rect.x, rect.y, rect.width, rect.height]
      .map((part: Json) => lengthCss(part, view))
      .join(" ");
    return `xywh(${parts}${clipRoundCss(rect.round, view)})`;
  }
  if (shape.rect) {
    const rect = shape.rect;
    const edge = (value: Json | string) =>
      typeof value === "string" ? value : lengthCss(value as Json, view);
    const parts = [rect.top, rect.right, rect.bottom, rect.left].map(edge).join(" ");
    return `rect(${parts}${clipRoundCss(rect.round, view)})`;
  }
  if (shape.circle) {
    const circle = shape.circle;
    const radius = circle.radius !== undefined ? clipRadiusCss(circle.radius, view) : "";
    const center = circle.center ? ` ${clipCenterCss(circle.center, view)}` : "";
    return `circle(${`${radius}${center}`.trim()})`;
  }
  if (shape.ellipse) {
    const ellipse = shape.ellipse;
    let radiusX = ellipse.radiusX !== undefined ? clipRadiusCss(ellipse.radiusX, view) : "";
    let radiusY = ellipse.radiusY !== undefined ? clipRadiusCss(ellipse.radiusY, view) : "";
    // One radial-size keyword sizes both axes in the source grammar; the CSS ellipse()
    // function accepts keywords only as a pair, so the single keyword serializes twice.
    if (radiusX && !radiusY && radiusX.includes("-side")) radiusY = radiusX;
    if (radiusY && !radiusX && radiusY.includes("-side")) radiusX = radiusY;
    const radii = [radiusX, radiusY].filter(Boolean).join(" ");
    const center = ellipse.center ? ` ${clipCenterCss(ellipse.center, view)}` : "";
    return `ellipse(${`${radii}${center}`.trim()})`;
  }
  if (shape.polygon) {
    const polygon = shape.polygon;
    const points = (polygon.points ?? [])
      .map((point: Json) => `${lengthCss(point.x, view)} ${lengthCss(point.y, view)}`)
      .join(", ");
    if (!points) return undefined;
    const prefix = [
      polygon.fillRule ? String(polygon.fillRule) : undefined,
      polygon.round ? `round ${lengthCss(polygon.round, view)}` : undefined,
    ]
      .filter(Boolean)
      .join(" ");
    return `polygon(${prefix ? `${prefix}, ` : ""}${points})`;
  }
  if (typeof shape.box === "string") return clipBoxCss(shape.box);
  return undefined;
}

// Fixture cells carry exactly one clip; the reference never exercises the multi-shape
// intersection the adapter reports unsupported.
export function clipShapeCss(value: Json | undefined, view: View): string | undefined {
  if (!value || value.kind !== "clipShape") return undefined;
  const clip = (value.clips ?? [])[0];
  if (!clip) return undefined;
  const css = clipShapeShapeCss(clip.shape ?? {}, view);
  if (css === undefined) return undefined;
  if (typeof clip.shape?.box === "string") return css;
  const box = clip.referenceBox ? clipBoxCss(String(clip.referenceBox)) : undefined;
  return [css, box].filter(Boolean).join(" ");
}

function fillAxisCss(axis: Json | undefined, view: View): string {
  const alignment = Number(axis?.alignment ?? 0) * 100;
  const offset = axis?.offset ? lengthCss(axis.offset, view) : undefined;
  if (!offset) return `${alignment}%`;
  if (alignment === 0) return offset;
  if (alignment === 100 && offset.startsWith("-")) return `calc(100% - ${offset.slice(1)})`;
  return `calc(${alignment}% + ${offset})`;
}

function fillPositionCss(position: Json | undefined, view: View): string {
  return `${fillAxisCss(position?.x, view)} ${fillAxisCss(position?.y, view)}`;
}

function fillPaintCss(paint: Json, view: View): string | undefined {
  switch (paint.kind) {
    case "solid":
      return `linear-gradient(${paint.color}, ${paint.color})`;
    case "linearGradient":
    case "radialGradient":
    case "conicGradient":
      return gradientCss(
        paint,
        (value) => lengthCss(value, view),
        (value) => fillPositionCss(value, view),
      );
    case "image": {
      const reference = paint.reference;
      if (reference?.kind === "external") return `url(${JSON.stringify(reference.url)})`;
      return undefined;
    }
    default:
      return undefined;
  }
}

function fillRepeatCss(repeat: Json | undefined): string {
  const mode = (value: string | undefined) =>
    String(value ?? "repeat").replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);
  if (!repeat) return "repeat";
  return `${mode(repeat.x)} ${mode(repeat.y)}`;
}

function fillSizeCss(size: Json | undefined, view: View): string {
  if (!size) return "auto";
  switch (size.kind) {
    case "cover":
    case "contain":
      return size.kind;
    case "explicit": {
      const width = size.width ? lengthCss(size.width, view) : "auto";
      const height = size.height ? lengthCss(size.height, view) : "auto";
      return `${width} ${height}`;
    }
    default:
      return "auto";
  }
}

function fillBoxCss(box: Json | string | undefined, fallback: string): string {
  return String(box ?? fallback).replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);
}

function fillLayersCss(value: Json | undefined, view: View): string[] {
  if (!value || value.kind !== "fillLayers") return [];
  const layers = [...(value.layers ?? [])].reverse();
  const images: string[] = [];
  const sizes: string[] = [];
  const positions: string[] = [];
  const repeats: string[] = [];
  const origins: string[] = [];
  const clips: string[] = [];
  for (const layer of layers) {
    const image = fillPaintCss(layer.paint, view);
    if (!image) continue;
    images.push(image);
    sizes.push(fillSizeCss(layer.size, view));
    positions.push(fillPositionCss(layer.position, view));
    repeats.push(fillRepeatCss(layer.repeat));
    origins.push(fillBoxCss(layer.origin, "padding-box"));
    clips.push(fillBoxCss(layer.clip, "border-box"));
  }
  return [
    `background-image: ${images.length ? images.join(", ") : "none"}`,
    `background-size: ${sizes.join(", ") || "auto"}`,
    `background-position: ${positions.join(", ") || "0% 0%"}`,
    `background-repeat: ${repeats.join(", ") || "repeat"}`,
    `background-origin: ${origins.join(", ") || "padding-box"}`,
    `background-clip: ${clips.join(", ") || "border-box"}`,
  ];
}

/**
 * The CSS side of a model start or end spacing. The model's start and end are the left and
 * right sides, ordered by the direction, in every writing mode (source model, spacing
 * sides); in a horizontal writing mode those are the CSS inline sides.
 */
function startEndSide(prefix: string, start: boolean, values: Record<string, Json>): string {
  const mode = keywordOf(values.writingMode);
  if (mode === undefined || mode === "horizontal-tb")
    return `${prefix}-inline-${start ? "start" : "end"}`;
  const rtl = keywordOf(values.writingDirection) === "rtl";
  return `${prefix}-${start !== rtl ? "left" : "right"}`;
}

function push(css: string[], property: string, value: string | undefined): void {
  if (value !== undefined && value !== "") css.push(`${property}: ${value}`);
}

function pushLength(
  css: string[],
  property: string,
  modelProperty: string,
  value: Json | undefined,
  view: View,
): void {
  void modelProperty;
  push(css, property, scalarCss(value, view));
}

function pushNumber(css: string[], property: string, value: Json | undefined): void {
  if (value?.kind === "number") push(css, property, String(value.value));
}

function pushColor(css: string[], property: string, value: Json | undefined): void {
  if (value?.kind === "color") push(css, property, String(value.css ?? value.value));
}

function pushKeyword(css: string[], property: string, value: Json | undefined): void {
  const keywordValue = keywordOf(value);
  if (keywordValue !== undefined) push(css, property, keywordValue);
}

/**
 * Independent browser-native rendering of one neutral declaration. This is the oracle the
 * adapter is compared with; custom neutral concepts are expanded explicitly instead of
 * reusing adapter code.
 */
export function referenceCssFor(
  property: string,
  value: Json,
  view: View,
  allValues: Record<string, Json> = {},
  tag = "div",
): string[] {
  const css: string[] = [];
  const scalar = scalarCss(value, view);
  const keywordValue = keywordOf(value);
  switch (property) {
    case "fillPaint":
      push(css, "fill", paintCss(value, view));
      break;
    case "strokePaint":
      push(css, "stroke", paintCss(value, view));
      break;
    case "fillOpacity":
      push(css, "fill-opacity", scalar);
      break;
    case "strokeOpacity":
      push(css, "stroke-opacity", scalar);
      break;
    case "strokeWidth":
      push(css, "stroke-width", scalar);
      break;
    case "strokeLineCap":
      push(css, "stroke-linecap", scalar);
      break;
    case "strokeLineJoin":
      push(css, "stroke-linejoin", scalar);
      break;
    case "strokeMiterlimit":
      push(css, "stroke-miterlimit", scalar);
      break;
    case "strokeDashArray":
      push(css, "stroke-dasharray", dashArrayCss(value, view));
      break;
    case "strokeDashOffset":
      push(css, "stroke-dashoffset", scalar);
      break;
    case "display":
    case "overflowX":
      push(css, property === "overflowX" ? "overflow-x" : property, scalar);
      break;
    case "float":
      pushKeyword(css, "float", value);
      break;
    case "clear":
      pushKeyword(css, "clear", value);
      break;
    case "overflowY":
      push(css, "overflow-y", scalar);
      break;
    case "scrollbarWidth":
      pushKeyword(css, "scrollbar-width", value);
      break;
    case "scrollbarGutter":
      pushKeyword(css, "scrollbar-gutter", value);
      break;
    case "scrollbarColor": {
      if (value?.kind === "scrollbarColor") {
        push(
          css,
          "scrollbar-color",
          `${String(value.thumbCss ?? value.thumb)} ${String(value.trackCss ?? value.track)}`,
        );
      } else {
        pushKeyword(css, "scrollbar-color", value);
      }
      break;
    }
    case "direction":
      if (
        keywordValue === "row" ||
        keywordValue === "column" ||
        keywordValue === "row-reverse" ||
        keywordValue === "column-reverse"
      ) {
        css.push("display: flex", `flex-direction: ${keywordValue}`);
      } else if (keywordValue === "overlay") {
        css.push("display: grid");
      }
      break;
    case "alignItems": {
      const mapped =
        keywordValue === "start"
          ? "flex-start"
          : keywordValue === "end"
            ? "flex-end"
            : keywordValue;
      push(css, "align-items", mapped);
      break;
    }
    case "justifyContent": {
      const mapped = keywordValue
        ?.replace(/^start$/, "flex-start")
        .replace(/^end$/, "flex-end")
        .replace(/([a-z])([A-Z])/g, "$1-$2")
        .toLowerCase();
      push(css, "justify-content", mapped);
      break;
    }
    case "justifyItems":
    case "justifySelf":
    case "alignSelf":
    case "alignContent": {
      const flexEdges = property === "alignSelf" || property === "alignContent";
      const mapped = keywordValue
        ?.replace(/^start$/, flexEdges ? "flex-start" : "start")
        .replace(/^end$/, flexEdges ? "flex-end" : "end")
        .replace(/([a-z])([A-Z])/g, "$1-$2")
        .toLowerCase();
      const cssProperty = property.replace(/([a-z])([A-Z])/g, "$1-$2").toLowerCase();
      push(css, cssProperty, mapped);
      break;
    }
    case "wrap":
      // CSS Flexbox 2 writes the direction and the balancing as two words.
      push(css, "flex-wrap", scalar === "balance-reverse" ? "wrap-reverse balance" : scalar);
      break;
    case "grow":
      pushNumber(css, "flex-grow", value);
      break;
    case "shrink":
      pushNumber(css, "flex-shrink", value);
      break;
    case "order":
      pushNumber(css, "order", value);
      break;
    case "flexBasis":
      push(css, "flex-basis", scalar);
      break;
    case "gridColumnMinimum": {
      const minimum = keywordValue === "single" ? "0px" : scalar;
      if (minimum)
        css.push(
          `grid-template-columns: repeat(${keywordValue === "single" ? "1" : "auto-fit"}, minmax(${minimum}, 1fr))`,
        );
      break;
    }
    case "rowGap":
      pushLength(css, "row-gap", property, value, view);
      break;
    case "columnGap":
      pushLength(css, "column-gap", property, value, view);
      break;
    case "gap":
      pushLength(css, "gap", property, value, view);
      break;
    case "columnCount":
      push(css, "column-count", scalar);
      break;
    case "columnWidth":
      push(css, "column-width", scalar);
      break;
    case "columnFill":
      pushKeyword(css, "column-fill", value);
      break;
    case "columnSpan":
      pushKeyword(css, "column-span", value);
      break;
    case "breakInside":
      pushKeyword(css, "break-inside", value);
      break;
    case "paddingTop":
      pushLength(css, "padding-top", property, value, view);
      break;
    case "paddingBottom":
      pushLength(css, "padding-bottom", property, value, view);
      break;
    case "paddingStart":
      pushLength(css, startEndSide("padding", true, allValues), property, value, view);
      break;
    case "paddingEnd":
      pushLength(css, startEndSide("padding", false, allValues), property, value, view);
      break;
    case "marginTop":
    case "marginBottom":
      push(css, property === "marginTop" ? "margin-top" : "margin-bottom", keywordValue ?? scalar);
      break;
    case "marginStart":
    case "marginEnd":
      push(
        css,
        startEndSide("margin", property === "marginStart", allValues),
        keywordValue ?? scalar,
      );
      break;
    case "width":
    case "height":
    case "minWidth":
    case "maxWidth":
    case "minHeight":
    case "maxHeight": {
      const name = property.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
      // A largest size of `auto` sets no limit, as `none` does.
      const unlimited = property.startsWith("max") && keywordValue === "auto";
      push(css, name, unlimited ? "none" : sizeCss(value, view));
      break;
    }
    case "color":
      pushColor(css, "color", value);
      break;
    case "backgroundClip":
      pushKeyword(css, "background-clip", value);
      break;
    case "background":
      pushColor(css, "background-color", value);
      break;
    case "borderColor":
      pushColor(css, "border-color", value);
      break;
    case "opacity":
      pushNumber(css, "opacity", value);
      break;
    case "zoom":
      if (value.kind === "number") push(css, "zoom", String(value.value));
      else pushKeyword(css, "zoom", value);
      break;
    case "fontFamily":
      if (value.kind === "keyword") push(css, "font-family", value.value);
      break;
    case "fontSize":
      pushLength(css, "font-size", property, value, view);
      break;
    case "fontWeight":
      pushNumber(css, "font-weight", value);
      break;
    case "fontStyle":
      pushKeyword(css, "font-style", value);
      break;
    case "lineHeight": {
      const spacing = scalarCss(allValues.lineSpacing, view);
      if (spacing) {
        const base = value.kind === "number" ? `${value.value}em` : scalar;
        push(css, "line-height", `calc(${base ?? "1em"} + ${spacing})`);
      } else if (value.kind === "number") {
        push(css, "line-height", String(value.value));
      } else {
        pushLength(css, "line-height", property, value, view);
      }
      break;
    }
    case "lineSpacing": {
      const baseValue = allValues.lineHeight;
      const base =
        baseValue?.kind === "number" ? `${baseValue.value}em` : scalarCss(baseValue, view);
      const spacing = scalarCss(value, view);
      if (spacing) push(css, "line-height", `calc(${base ?? "1em"} + ${spacing})`);
      break;
    }
    case "letterSpacing":
      pushLength(css, "letter-spacing", property, value, view);
      break;
    case "textAlign":
      pushKeyword(css, "text-align", value);
      break;
    case "textDecoration":
      pushKeyword(css, "text-decoration", value);
      break;
    case "textDecorationLine":
      pushKeyword(css, "text-decoration-line", value);
      break;
    case "textDecorationColor":
      pushColor(css, "text-decoration-color", value);
      break;
    case "textDecorationStyle":
      pushKeyword(css, "text-decoration-style", value);
      break;
    case "textDecorationThickness":
      pushLength(css, "text-decoration-thickness", property, value, view);
      break;
    case "textUnderlineOffset":
      pushLength(css, "text-underline-offset", property, value, view);
      break;
    case "textUnderlinePosition":
      pushKeyword(css, "text-underline-position", value);
      break;
    case "textDecorationSkipInk":
      pushKeyword(css, "text-decoration-skip-ink", value);
      break;
    case "borderCollapse":
      pushKeyword(css, "border-collapse", value);
      break;
    case "tableLayout":
      // `grow` writes its column widths on the cells (growTableNode).
      if (keywordValue === "grow") push(css, "table-layout", "auto");
      else pushKeyword(css, "table-layout", value);
      break;
    case "borderSpacing":
      push(css, "border-spacing", borderSpacingCss(value, view));
      break;
    case "verticalAlign":
      if (keywordOf(value) === "baseline-middle")
        push(css, "vertical-align", "-webkit-baseline-middle");
      else if (keywordOf(value) === "text-middle" || keywordOf(value) === "line-middle")
        css.push(...middleAlignCss(String(keywordOf(value)), allValues));
      else pushKeyword(css, "vertical-align", value);
      break;
    case "textTransform":
      pushKeyword(css, "text-transform", value);
      break;
    case "overflowWrap":
      pushKeyword(css, "overflow-wrap", value);
      break;
    case "whiteSpace":
      pushKeyword(css, "white-space", value);
      break;
    case "wordBreak":
      pushKeyword(css, "word-break", value);
      break;
    case "fontFeatures": {
      if (value.kind !== "fontFeatures" || !Array.isArray(value.settings)) break;
      const list = value.settings
        .filter(
          (setting: Json) =>
            typeof setting?.tag === "string" &&
            setting.tag.length === 4 &&
            typeof setting?.value === "number",
        )
        .map((setting: Json) => `"${setting.tag}" ${setting.value}`);
      if (list.length) css.push(`font-feature-settings: ${list.join(", ")}`);
      break;
    }
    case "fontVariationAxes": {
      if (value.kind !== "fontVariationAxes" || !Array.isArray(value.axes)) break;
      const axes = value.axes.filter(
        (axis: Json) =>
          typeof axis?.tag === "string" && axis.tag.length === 4 && typeof axis?.value === "number",
      );
      if (axes.length) {
        css.push(
          `font-variation-settings: ${axes.map((axis: Json) => `"${axis.tag}" ${axis.value}`).join(", ")}`,
        );
      }
      if (!axes.some((axis: Json) => axis.tag === "opsz")) {
        // Without an opsz entry the model proves optical sizing off; the browser
        // default would otherwise instantiate opsz at the font size on its own.
        css.push("font-optical-sizing: none");
      }
      break;
    }
    case "fontOpticalSize":
      // `auto` sizes by the font size, with no optical size of an earlier declaration.
      if (keywordValue === "auto")
        css.push("font-optical-sizing: auto", "font-variation-settings: normal");
      else if (value.kind === "length" || value.kind === "clamp")
        css.push(
          "font-optical-sizing: none",
          `font-variation-settings: "opsz" ${opticalSizeNumber(value, allValues, view)}`,
        );
      break;
    case "backdropBlur":
      if (value.kind === "filters") push(css, "backdrop-filter", filtersText(value, view));
      else if (scalar) push(css, "backdrop-filter", `blur(${scalar})`);
      break;
    case "filter":
      if (value.kind === "filters") push(css, "filter", filtersText(value, view));
      else pushKeyword(css, "filter", value);
      break;
    case "position":
      pushKeyword(css, "position", value);
      break;
    case "top":
    case "right":
    case "bottom":
    case "left":
      push(css, property, keywordValue ?? scalar);
      break;
    case "zIndex":
      if (value.kind === "number") push(css, "z-index", String(value.value));
      else pushKeyword(css, "z-index", value);
      break;
    case "borderRadius":
      pushLength(css, "border-radius", property, value, view);
      break;
    case "borderWidth":
      pushLength(css, "border-width", property, value, view);
      break;
    case "borderTopLeftRadius":
    case "borderTopRightRadius":
    case "borderBottomRightRadius":
    case "borderBottomLeftRadius":
    case "borderTopWidth":
    case "borderRightWidth":
    case "borderBottomWidth":
    case "borderLeftWidth": {
      const name = property.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
      pushLength(css, name, property, value, view);
      break;
    }
    case "borderStyle":
    case "borderTopStyle":
    case "borderRightStyle":
    case "borderBottomStyle":
    case "borderLeftStyle": {
      const name = property.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
      pushKeyword(css, name, value);
      break;
    }
    case "borderTopColor":
    case "borderRightColor":
    case "borderBottomColor":
    case "borderLeftColor": {
      const name = property.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
      pushColor(css, name, value);
      break;
    }
    case "outlineWidth":
      pushLength(css, "outline-width", property, value, view);
      break;
    case "outlineOffset":
      pushLength(css, "outline-offset", property, value, view);
      break;
    case "outlineStyle":
      pushKeyword(css, "outline-style", value);
      break;
    case "outlineColor":
      pushColor(css, "outline-color", value);
      break;
    case "dotRadius":
    case "dotColor":
    case "tileWidth":
    case "tileHeight": {
      const radius = scalarCss(allValues.dotRadius ?? length(1), view) ?? "1px";
      const dot = scalarCss(allValues.dotColor ?? color("#000000"), view) ?? "#000000";
      const width = scalarCss(allValues.tileWidth ?? length(8), view) ?? "8px";
      const height = scalarCss(allValues.tileHeight ?? length(8), view) ?? "8px";
      css.push(
        `background-image: radial-gradient(circle at center, ${dot} 0, ${dot} ${radius}, transparent ${radius}, transparent 100%)`,
        `background-size: ${width} ${height}`,
      );
      break;
    }
    case "boxShadow":
      if (value.kind === "keyword") push(css, "box-shadow", value.value);
      break;
    case "shadowX":
    case "shadowY":
    case "shadowBlur":
    case "shadowSpread":
    case "shadowColor": {
      if (!allValues.boxShadow) {
        const part = (entry: Json | undefined, fallback: string) =>
          scalarCss(entry, view) ?? fallback;
        push(
          css,
          "box-shadow",
          `${part(allValues.shadowX, "0px")} ${part(allValues.shadowY, "0px")} ${part(allValues.shadowBlur, "0px")} ${part(allValues.shadowSpread, "0px")} ${part(allValues.shadowColor, "#000000")}`,
        );
      }
      break;
    }
    case "writingDirection":
      pushKeyword(css, "direction", value);
      break;
    case "boxSizing":
      pushKeyword(css, "box-sizing", value);
      break;
    case "gridAutoFlow":
      if (keywordValue === "row" || keywordValue === "column")
        push(css, "grid-auto-flow", keywordValue);
      break;
    case "gridTemplateColumns":
    case "gridTemplateRows":
    case "gridAutoColumns":
    case "gridAutoRows": {
      if (value.kind === "tracks" && value.tracks.length) {
        const name = property.replace(/[A-Z]/g, (letter) => "-" + letter.toLowerCase());
        push(
          css,
          name,
          value.tracks.map((track: Json | string) => trackCss(track, view)).join(" "),
        );
      }
      break;
    }
    case "gridTemplateAreas": {
      const areas = gridAreasCss(value);
      if (areas) push(css, "grid-template-areas", areas);
      break;
    }
    case "gridColumnStart":
    case "gridRowStart": {
      const name = property === "gridColumnStart" ? "grid-column-start" : "grid-row-start";
      const line = gridLineCss(value);
      if (line) push(css, name, line);
      else pushKeyword(css, name, value);
      break;
    }
    case "gridColumnEnd":
    case "gridRowEnd": {
      const name = property === "gridColumnEnd" ? "grid-column-end" : "grid-row-end";
      const line = gridLineCss(value);
      if (line) push(css, name, line);
      else pushKeyword(css, name, value);
      break;
    }
    case "gridColumnSpan":
    case "gridRowSpan": {
      const column = property === "gridColumnSpan";
      const start = column ? allValues.gridColumnStart : allValues.gridRowStart;
      const end = column ? allValues.gridColumnEnd : allValues.gridRowEnd;
      if (value.kind === "number") {
        if (isDefiniteGridLine(end) && !isDefiniteGridLine(start) && start === undefined) {
          push(css, column ? "grid-column-start" : "grid-row-start", `span ${value.value}`);
        } else if (!isDefiniteGridLine(end) && end === undefined) {
          push(css, column ? "grid-column-end" : "grid-row-end", `span ${value.value}`);
        }
      }
      break;
    }
    case "transform":
      push(css, "transform", transformCss(value, view));
      break;
    case "transformOriginX":
    case "transformOriginY": {
      const x =
        scalarCss(property === "transformOriginX" ? value : allValues.transformOriginX, view) ??
        "center";
      const y =
        scalarCss(property === "transformOriginY" ? value : allValues.transformOriginY, view) ??
        "center";
      push(css, "transform-origin", `${x} ${y}`);
      break;
    }
    case "clipShape":
      push(css, "clip-path", clipShapeCss(value, view));
      break;
    case "replacedContentFit":
      pushKeyword(css, "object-fit", value);
      break;
    case "replacedContentPosition":
      if (value.kind === "position") push(css, "object-position", fillPositionCss(value, view));
      break;
    case "isolation":
      pushKeyword(css, "isolation", value);
      break;
    case "appearance":
      pushKeyword(css, "appearance", value);
      break;
    case "visibility":
      pushKeyword(css, "visibility", value);
      break;
    case "tabSize":
      push(css, "tab-size", scalar);
      break;
    case "listStyleType":
      pushKeyword(css, "list-style-type", value);
      break;
    case "listStylePosition":
      pushKeyword(css, "list-style-position", value);
      break;
    case "inlineTruncation":
      pushKeyword(css, "text-overflow", value);
      break;
    case "textIndent":
      push(css, "text-indent", scalar);
      break;
    case "lineBreakStrategy":
      // Native break selection lives in `text-wrap-style`; the model's `greedy`
      // is the initial `auto`. It still emits so a non-winning declaration
      // earlier in the reference cascade cannot leak through.
      if (keywordValue)
        push(css, "text-wrap-style", keywordValue === "greedy" ? "auto" : keywordValue);
      break;
    case "fieldSizing":
      pushKeyword(css, "field-sizing", value);
      break;
    case "maxLines": {
      // The legacy clamp spans several longhands, so a later `none` cannot undo an earlier
      // number declaration by itself; draw from the element's winning value only.
      const winner = allValues.maxLines ?? value;
      const ellipsis = allValues.blockEllipsis;
      if (winner.kind === "number" && ellipsis && keywordOf(ellipsis) !== "ellipsis") {
        // CSS Overflow 4 `line-clamp` without an ellipsis: the box ends after that many
        // lines and the rest is not drawn.
        push(css, "overflow-y", "clip");
        push(css, "max-height", `calc(${winner.value} * 1lh)`);
      } else if (winner.kind === "number") {
        const inline = keywordOf(allValues.display) === "inline-block";
        push(css, "display", inline ? "-webkit-inline-box" : "-webkit-box");
        push(css, "-webkit-box-orient", "vertical");
        push(css, "-webkit-line-clamp", String(winner.value));
      }
      break;
    }
    case "blockEllipsis":
      // The legacy clamp always draws its ellipsis.
      break;
    case "aspectRatio":
      if (value.kind === "number") push(css, "aspect-ratio", String(value.value));
      else pushKeyword(css, "aspect-ratio", value);
      break;
    case "fillLayers":
      css.push(...fillLayersCss(value, view));
      break;
    default:
      css.push(...(cellRow(property)?.css(value, view, allValues, tag) ?? []));
      break;
  }
  return css;
}

const INHERITED_PROPERTIES = new Set([
  "borderCollapse",
  "color",
  "fontFeatures",
  "fontVariationAxes",
  "fontFamily",
  "fontSize",
  "fontStyle",
  "fontWeight",
  "letterSpacing",
  "lineHeight",
  "listStyleType",
  "listStylePosition",
  "blockEllipsis",
  "overflowWrap",
  "textAlign",
  "textTransform",
  "tabSize",
  "textIndent",
  "textUnderlineOffset",
  "textUnderlinePosition",
  "textDecorationSkipInk",
  "lineBreakStrategy",
  "visibility",
  "whiteSpace",
  "wordBreak",
  "writingDirection",
  "writingMode",
  // SVG 2 section 13 property tables: the vector paint family inherits.
  "fillPaint",
  "fillOpacity",
  "strokePaint",
  "strokeWidth",
  "strokeLineCap",
  "strokeLineJoin",
  "strokeMiterlimit",
  "strokeDashArray",
  "strokeDashOffset",
  "strokeOpacity",
]);

const LOCATION: Json = {
  file: "src/Fixture.tsx",
  line: 1,
  column: 1,
  start: 0,
  end: 1,
};

function styleSource(text: string): Json {
  return { syntax: "inline", text, location: LOCATION };
}

function literalExpr(value: unknown): Json {
  return { kind: "literal", value };
}

function clone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

function modelNode(node: SceneNode): Json {
  const children: Json[] = [];
  if (node.text !== undefined) {
    children.push({
      kind: "text",
      id: `${node.id}/text`,
      parts: [literalExpr(node.text)],
      location: LOCATION,
    });
  }
  for (const child of node.children ?? []) children.push(modelNode(child));
  const props: Record<string, Json> = {};
  for (const [name, value] of Object.entries(node.props ?? {})) props[name] = literalExpr(value);
  const out: Json = {
    kind: "element",
    id: node.id,
    tag: node.tag ?? "div",
    location: LOCATION,
  };
  if (node.role) out.role = node.role;
  if (node.symbol) out.symbol = node.symbol;
  if (Object.keys(props).length) out.props = props;
  if (node.drawing) out.drawing = node.drawing;
  if (node.style?.length) {
    out.style = node.style.map((entry) => ({
      property: entry.property,
      value: entry.value,
      ...(entry.when ? { when: entry.when } : {}),
      from: {
        ...styleSource(entry.source ?? `${entry.property}: fixture`),
        ...(entry.userAgent ? { syntax: "userAgent" } : {}),
      },
    }));
  }
  if (children.length) out.children = children;
  if (node.generatedBoxes)
    out.generatedBoxes = Object.fromEntries(
      Object.entries(node.generatedBoxes).map(([side, box]) => [side, modelNode(box)]),
    );
  return out;
}

function tokenDefinitions(tokens: Json[]): Json[] {
  return tokens.map((token) => ({
    id: token.id,
    name: token.name,
    group: token.group ?? "other",
    value: token.value,
    syntax: "theme",
    location: LOCATION,
  }));
}

export function baseModel(root: SceneNode, tokens: Json[] = []): Json {
  const model: Json = {
    schemaVersion: 1,
    extractor: { name: "dui-render-web-fixture", version: "0.2.0" },
    files: [
      {
        path: "src/Fixture.tsx",
        language: "typescript",
        sha256: "0000000000000000000000000000000000000000000000000000000000000000",
      },
    ],
    components: [
      {
        id: "src/Fixture.tsx#Fixture",
        name: "Fixture",
        location: LOCATION,
        root: modelNode(root),
      },
    ],
  };
  if (tokens.length) model.tokens = tokenDefinitions(tokens);
  if (root.fonts?.length)
    model.documentStyle = {
      fontFaces: root.fonts.map((font) => ({
        id: `face-${font.family}`,
        family: font.family,
        screenEvidence: { status: "applies", media: "" },
        sources: [
          {
            kind: "asset",
            path: font.path,
            asset: `asset-${font.sha256}.ttf`,
            sha256: font.sha256,
            bytes: font.bytes,
            format: "truetype",
          },
        ],
        origin: "syntax",
        location: LOCATION,
      })),
    };
  annotateSceneListMarkers(model, root, new Map(tokens.map((token) => [token.id, token] as const)));
  return model;
}

function resolveSceneValue(
  value: Json,
  property: string,
  parentValues: Record<string, Json>,
  tokens: Map<string, Json>,
): Json | undefined {
  if (value.kind === "unresolved") return undefined;
  if (value.kind === "token") return value.resolved ?? tokens.get(value.token)?.value;
  if (value.kind === "keyword" && value.value === "inherit") {
    const inherited = parentValues[property];
    // A script level written as a step would step again on this element.
    return property === "mathDepth" && inherited?.kind === "keyword" ? value : inherited;
  }
  return value;
}

function nodeValues(
  node: SceneNode,
  parentValues: Record<string, Json>,
  tokens: Map<string, Json>,
): Record<string, Json> {
  const values: Record<string, Json> = {};
  for (const property of INHERITED_PROPERTIES) {
    if (parentValues[property]) values[property] = parentValues[property];
  }
  for (const declaration of node.style ?? []) {
    const resolved = resolveSceneValue(
      declaration.value,
      declaration.property,
      parentValues,
      tokens,
    );
    if (resolved) values[declaration.property] = resolved;
    else if (INHERITED_PROPERTIES.has(declaration.property)) delete values[declaration.property];
  }
  return values;
}

function referenceTag(node: SceneNode): string {
  if (node.role === "container") return "div";
  if (node.role === "text") return "span";
  if (node.role === "image") return "img";
  if (node.role === "button") return "button";
  if (node.role === "textField") return "input";
  if (node.role === "list") return "ul";
  if (node.role === "listItem") return "li";
  if (node.role === "scroll") return "div";
  if (node.role === "link") return "a";
  return node.tag ?? "div";
}

function referenceAttributes(node: SceneNode, own: Record<string, string> = {}): string {
  const attributes: string[] = Object.entries(own).map(
    ([name, value]) => `${name}="${attrEscape(value)}"`,
  );
  for (const [name, value] of Object.entries(node.props ?? {})) {
    if (
      name in own ||
      name.startsWith("on") ||
      name === "assetSrc" ||
      name === "intrinsicWidth" ||
      name === "intrinsicHeight" ||
      value === undefined ||
      value === null
    )
      continue;
    if (typeof value === "boolean") {
      if (value) attributes.push(name);
    } else {
      attributes.push(`${name}="${attrEscape(String(value))}"`);
    }
  }
  const tag = referenceTag(node);
  if (tag === "img" && !attributes.some((attribute) => attribute.startsWith("alt")))
    attributes.push('alt=""');
  if (tag === "a" && !attributes.some((attribute) => attribute.startsWith("href")))
    attributes.push('href="#"');
  return attributes.length ? ` ${attributes.join(" ")}` : "";
}

/**
 * Flutter `BoxFit.fitWidth` and `fitHeight` scale the content uniformly until one side meets
 * the box's, centred. That scale is CSS's `contain` where it is the smaller of the two side
 * ratios and `cover` where it is the larger (CSS Images 3 §5.5), from the box's pixel size
 * and the image's natural size. Any other value stays as it is.
 */
function fitByAxis(node: SceneNode, values: Record<string, Json>, value: Json): Json {
  if (value.kind !== "keyword" || !["fit-width", "fit-height"].includes(String(value.value)))
    return value;
  const box = (property: string) =>
    values[property]?.kind === "length" && values[property].unit === "px"
      ? Number(values[property].value)
      : Number.NaN;
  const across = box("width") / Number(node.props?.intrinsicWidth);
  const down = box("height") / Number(node.props?.intrinsicHeight);
  if (!(across > 0 && down > 0)) return value;
  const own = value.value === "fit-width" ? across : down;
  return { kind: "keyword", value: own <= Math.min(across, down) ? "contain" : "cover" };
}

/** The reference CSS of an element and the markup attributes its rows draw with. */
function referenceNodeCss(
  node: SceneNode,
  parentValues: Record<string, Json>,
  tokens: Map<string, Json>,
  view: View,
): { values: Record<string, Json>; css: string[]; attributes: Record<string, string> } {
  const values = nodeValues(node, parentValues, tokens);
  const tag = referenceTag(node);
  const css: string[] = [];
  const declared = new Set<string>();
  // Markup attributes some table rows draw with (an SVG view box), from the winning values.
  const attributes: Record<string, string> = {};
  for (const declaration of node.style ?? []) {
    const resolved = resolveSceneValue(
      declaration.value,
      declaration.property,
      parentValues,
      tokens,
    );
    if (!resolved) continue;
    declared.add(declaration.property);
    if (cellRow(declaration.property)?.ownTextOnly && node.text === undefined) continue;
    const fitted =
      declaration.property === "replacedContentFit" ? fitByAxis(node, values, resolved) : resolved;
    css.push(...referenceCssFor(declaration.property, fitted, view, values, tag));
    const own = cellRow(declaration.property)?.attributes?.(
      values[declaration.property] ?? resolved,
    );
    if (own) Object.assign(attributes, own);
  }
  for (const property of INHERITED_PROPERTIES) {
    const resolved = values[property];
    if (resolved && !declared.has(property))
      css.push(...referenceCssFor(property, resolved, view, values, tag));
  }
  // Table rows whose drawing places the children of the element that declares them.
  for (const property of Object.keys(parentValues)) {
    const childCss = cellRow(property)?.childCss;
    if (childCss) css.push(...childCss(parentValues[property], parentValues, values));
  }
  return { values, css, attributes };
}

/** The pseudo-elements of the model's `generatedBoxes` the reference writes as rules. */
const REFERENCE_PSEUDO_BOXES: [key: string, pseudo: string][] = [
  ["firstLetter", "first-letter"],
  ["firstLine", "first-line"],
];

/**
 * `::first-letter` and `::first-line` rules for an element's generated boxes, written from
 * their own reference CSS. Each rule's selector names the CSS it holds, so the reference
 * and the baseline, which share one page, never match each other's rules.
 */
function referencePseudoRules(
  node: SceneNode,
  values: Record<string, Json>,
  tokens: Map<string, Json>,
  view: View,
): { key?: string; html: string } {
  const rules: string[] = [];
  for (const [key, pseudo] of REFERENCE_PSEUDO_BOXES) {
    const box = node.generatedBoxes?.[key];
    if (box)
      rules.push(`::${pseudo}{${referenceNodeCss(box, values, tokens, view).css.join("; ")}}`);
  }
  if (!rules.length) return { html: "" };
  const name = `p${textHash(rules.join(""))}`;
  const html = rules.map((rule) => `[data-dui-reference-pseudo="${name}"]${rule}`).join("");
  return { key: name, html: `<style>${html.replace(/</g, "\\3c ")}</style>` };
}

/** A short hexadecimal FNV-1a hash of a text. */
function textHash(text: string): string {
  let hash = 0x811c9dc5;
  for (let index = 0; index < text.length; index += 1) {
    hash ^= text.charCodeAt(index);
    hash = Math.imul(hash, 0x01000193) >>> 0;
  }
  return hash.toString(16);
}

/** The pixel length a scene node declares last for a property. */
function declaredPx(node: SceneNode, property: string): number | undefined {
  const value = [...(node.style ?? [])]
    .reverse()
    .find((entry) => entry.property === property)?.value;
  return value?.kind === "length" && value.unit === "px" ? Number(value.value) : undefined;
}

/**
 * The positioned block the reference draws for a grid with `gridAutoFlow: row-lanes` (items
 * stack down columns) or `column-lanes` (items stack along rows), from the scene's pixel
 * lanes, gaps, padding and item lengths. Each item goes to the lane that ends first, the
 * earlier lane of two that end alike, one gap behind the item before it, and fills its lane
 * across. The grid is as long as its longest lane, and as wide or high as its lanes across.
 */
function laneGridHtml(
  node: SceneNode,
  values: Record<string, Json>,
  children: string[],
): { css: string[]; children: string[] } | undefined {
  const flow = values.gridAutoFlow;
  if (flow?.kind !== "keyword" || (flow.value !== "row-lanes" && flow.value !== "column-lanes"))
    return undefined;
  const down = flow.value === "row-lanes";
  const lanes = values[down ? "gridTemplateColumns" : "gridTemplateRows"];
  const sizes: number[] = (lanes?.tracks ?? []).map((track: Json) => {
    if (track?.unit !== "px") throw new Error("lane grid references need pixel lanes");
    return Number(track.value);
  });
  const across = declaredPx(node, down ? "columnGap" : "rowGap") ?? 0;
  const gap = declaredPx(node, down ? "rowGap" : "columnGap") ?? 0;
  const left = declaredPx(node, "paddingStart") ?? 0;
  const top = declaredPx(node, "paddingTop") ?? 0;
  const offsets = sizes.map((_, lane) =>
    sizes.slice(0, lane).reduce((sum, size) => sum + size + across, 0),
  );
  const ends = sizes.map(() => 0);
  let longest = 0;
  const placed = (node.children ?? []).map((child, index) => {
    const along = declaredPx(child, down ? "height" : "width");
    if (along === undefined) throw new Error("lane grid references need pixel item lengths");
    const lane = ends.indexOf(Math.min(...ends));
    const start = ends[lane];
    ends[lane] = start + along + gap;
    longest = Math.max(longest, start + along);
    const [x, y] = down ? [offsets[lane], start] : [start, offsets[lane]];
    const [width, height] = down ? [sizes[lane], along] : [along, sizes[lane]];
    const box = `position: absolute; left: ${left + x}px; top: ${top + y}px; width: ${width}px; height: ${height}px; `;
    return children[index].replace('style="', `style="${box}`);
  });
  const acrossLength = sizes.reduce((sum, size) => sum + size, 0) + across * (sizes.length - 1);
  const css = ["display: block", "position: relative"];
  if (down) css.push(`height: ${longest}px`);
  else css.push(`height: ${acrossLength}px`, `min-width: ${longest}px`);
  return { css, children: placed };
}

/**
 * A table with `tableLayout: grow` as an automatic table whose cells declare the widths of
 * their columns: each column as wide as its widest cell asks for (the declared pixel width of
 * the cell's blocks, its side borders and paddings), and the table's width less its border
 * spacing and those widths shared by the largest `grow` of the column's cells.
 */
function growTableNode(node: SceneNode): SceneNode {
  const last = [...(node.style ?? [])].reverse().find((entry) => entry.property === "tableLayout");
  if (node.tag !== "table" || last?.value?.kind !== "keyword" || last.value.value !== "grow")
    return node;
  const rows = (node.children ?? []).filter((child) => child.tag === "tr");
  const spacingValue = [...(node.style ?? [])]
    .reverse()
    .find((entry) => entry.property === "borderSpacing")?.value;
  const spacing = Number(spacingValue?.horizontal?.value ?? Number.NaN);
  const width = declaredPx(node, "width");
  if (!rows.length || !Number.isFinite(spacing) || width === undefined)
    throw new Error("growing table references need rows, a pixel width and border spacing");
  const edges = (cell: SceneNode) =>
    ["paddingStart", "paddingEnd"].reduce((sum, side) => sum + (declaredPx(cell, side) ?? 0), 0) +
    2 * (declaredPx(cell, "borderWidth") ?? 0);
  const count = rows[0].children?.length ?? 0;
  const wanted = Array.from({ length: count }, (_, column) =>
    Math.max(
      ...rows.map((row) => {
        const cell = row.children?.[column];
        if (!cell) throw new Error("growing table references need full rows");
        const blocks = (cell.children ?? []).map((block) => declaredPx(block, "width") ?? 0);
        return Math.max(0, ...blocks) + edges(cell);
      }),
    ),
  );
  const shares = Array.from({ length: count }, (_, column) =>
    Math.max(
      ...rows.map((row) => {
        const grow = row.children?.[column]?.style?.find((entry) => entry.property === "grow");
        return grow?.value?.kind === "number" ? Number(grow.value.value) : 0;
      }),
    ),
  );
  const room = width - spacing * (count + 1) - wanted.reduce((sum, each) => sum + each, 0);
  const shared = shares.reduce((sum, share) => sum + share, 0);
  if (room <= 0 || shared <= 0) throw new Error("growing table references need room to share");
  return {
    ...node,
    children: (node.children ?? []).map((row) =>
      row.tag !== "tr"
        ? row
        : {
            ...row,
            children: (row.children ?? []).map((cell, column) => ({
              ...cell,
              style: [
                ...(cell.style ?? []),
                decl(
                  "width",
                  length(wanted[column] + (room * shares[column]) / shared - edges(cell)),
                ),
              ],
            })),
          },
    ),
  };
}

function referenceHtmlNode(
  sceneNode: SceneNode,
  parentValues: Record<string, Json>,
  tokens: Map<string, Json>,
  view: View,
): string {
  const node = growTableNode(sceneNode);
  const { values, css, attributes } = referenceNodeCss(node, parentValues, tokens, view);
  const tag = referenceTag(node);
  const pseudo = referencePseudoRules(node, values, tokens, view);
  if (pseudo.key) attributes["data-dui-reference-pseudo"] = pseudo.key;
  const overlay = values.direction?.kind === "keyword" && values.direction.value === "overlay";
  const children: string[] = [];
  // A table row that draws on the glyphs writes the element's own text in its construction.
  const textHtml = [...new Set((node.style ?? []).map((entry) => entry.property))]
    .map((property) => cellRow(property)?.textHtml)
    .find((hook) => hook !== undefined);
  if (node.text !== undefined)
    children.push(textHtml ? textHtml(htmlEscape(node.text), values, view) : htmlEscape(node.text));
  for (const child of node.children ?? []) {
    let html = referenceHtmlNode(child, values, tokens, view);
    if (overlay) html = html.replace('style="', 'style="grid-area: 1/1; ');
    children.push(html);
  }
  const lanes = laneGridHtml(node, values, children.slice(node.text === undefined ? 0 : 1));
  if (lanes) {
    css.push(...lanes.css);
    children.splice(node.text === undefined ? 0 : 1, lanes.children.length, ...lanes.children);
  }
  // Table rows drawn with a box over the content (a foreground layer).
  for (const property of new Set((node.style ?? []).map((entry) => entry.property))) {
    const appendHtml = cellRow(property)?.appendHtml;
    const own = values[property];
    if (appendHtml && own) children.push(appendHtml(own, view, values));
  }
  const style = css.length ? ` style="${attrEscape(css.join("; "))}"` : "";
  const markup = referenceAttributes(node, attributes);
  if (["img", "input", "br"].includes(tag)) return `${pseudo.html}<${tag}${markup}${style}>`;
  return `${pseudo.html}<${tag}${markup}${style}>${children.join("")}</${tag}>`;
}

export function sceneHtml(scene: SceneNode, tokens: Json[], view: View): string {
  return referenceHtmlNode(
    scene,
    {},
    new Map(tokens.map((token) => [token.id, token] as const)),
    view,
  );
}

function collectModelElements(node: Json, out: Map<string, Json>): void {
  if (node?.kind === "element" && typeof node.id === "string") out.set(node.id, node);
  for (const child of node?.children ?? []) collectModelElements(child, out);
  if (node?.kind === "element" && node.generatedBoxes)
    for (const child of [node.generatedBoxes.before, node.generatedBoxes.after])
      if (child) collectModelElements(child, out);
  if (node?.kind === "element" && node.generatedText) {
    for (const child of node.generatedText.before?.children ?? []) collectModelElements(child, out);
    for (const child of node.generatedText.after?.children ?? []) collectModelElements(child, out);
  }
}

function alphabeticMarker(value: number): string | undefined {
  if (value <= 0) return undefined;
  let remaining = value;
  let out = "";
  while (remaining > 0) {
    remaining -= 1;
    out = String.fromCharCode(97 + (remaining % 26)) + out;
    remaining = Math.floor(remaining / 26);
  }
  return out;
}

function predefinedMarkerText(style: string, ordinal: number): string | undefined {
  if (style === "disc") return "\u2022 ";
  if (style === "circle") return "\u25e6 ";
  if (style === "square") return "\u25aa ";
  if (style === "decimal") return `${ordinal}. `;
  if (style === "lower-alpha" || style === "lower-latin") {
    const alpha = alphabeticMarker(ordinal);
    return alpha ? `${alpha}. ` : `${ordinal}. `;
  }
  return undefined;
}

function markerKeyword(value: Json | undefined): string | undefined {
  return value?.kind === "keyword" && typeof value.value === "string" ? value.value : undefined;
}

function markerFont(values: Record<string, Json>): Json {
  const family = values.fontFamily;
  const size = values.fontSize;
  if (!family || !size) {
    return { kind: "unresolved", reason: "marker font evidence is missing" };
  }
  return {
    kind: "resolved",
    family,
    size,
    weight: values.fontWeight ?? keyword("normal"),
    style: values.fontStyle ?? keyword("normal"),
    letterSpacing: values.letterSpacing ?? keyword("normal"),
    lineHeight: values.lineHeight ?? keyword("normal"),
    whiteSpace: keyword("pre"),
    textTransform: keyword("none"),
    variantNumeric: keyword("tabular-nums"),
  };
}

type MarkerInputState = { value?: Json; unresolved?: string };
type MarkerInputStates = {
  listStyleType: MarkerInputState;
  listStylePosition: MarkerInputState;
  listStyleImage: MarkerInputState;
};

function copyMarkerInputStates(states: MarkerInputStates): MarkerInputStates {
  return {
    listStyleType: { ...states.listStyleType },
    listStylePosition: { ...states.listStylePosition },
    listStyleImage: { ...states.listStyleImage },
  };
}

function markerInputState(
  value: Json,
  property: keyof MarkerInputStates,
  inherited: MarkerInputState,
  tokens: Map<string, Json>,
): MarkerInputState {
  if (value.kind === "unresolved") {
    return { unresolved: String(value.reason ?? `${property} is unresolved`) };
  }
  if (value.kind === "token") {
    const resolved = value.resolved ?? tokens.get(String(value.token))?.value;
    return resolved
      ? markerInputState(resolved, property, inherited, tokens)
      : { unresolved: `${property} token is not proven` };
  }
  if (value.kind === "keyword" && value.value === "inherit") return { ...inherited };
  return { value };
}

function markerInputStates(
  node: SceneNode,
  parent: MarkerInputStates,
  tokens: Map<string, Json>,
): MarkerInputStates {
  const states = copyMarkerInputStates(parent);
  for (const declaration of node.style ?? []) {
    const property = declaration.property as keyof MarkerInputStates;
    if (!(property in states)) continue;
    states[property] = markerInputState(declaration.value, property, parent[property], tokens);
  }
  return states;
}

function markerInputValue(
  state: MarkerInputState,
  fallback: string,
): { value?: Json; unresolved?: string } {
  if (state.unresolved) return { unresolved: state.unresolved };
  return { value: state.value ?? keyword(fallback) };
}

function markerContent(
  typeState: MarkerInputState,
  imageState: MarkerInputState,
  ordinal: number,
): Json {
  const image = markerInputValue(imageState, "none");
  if (image.unresolved) return { kind: "unresolved", reason: image.unresolved };
  if (image.value && markerKeyword(image.value) !== "none") {
    return image.value.kind === "image"
      ? { kind: "image", image: image.value }
      : {
          kind: "unresolved",
          reason: "list marker image is not a proven image",
        };
  }
  const type = markerInputValue(typeState, "disc");
  if (type.unresolved) return { kind: "unresolved", reason: type.unresolved };
  const style = markerKeyword(type.value);
  if (style === "none") return { kind: "none" };
  const text = style ? predefinedMarkerText(style, ordinal) : undefined;
  return text
    ? { kind: "text", text, counterStyle: style }
    : {
        kind: "unresolved",
        reason: `list counter style ${style ?? "unknown"} is not a supported predefined counter style`,
      };
}

function annotateSceneListMarkers(model: Json, scene: SceneNode, tokens: Map<string, Json>): void {
  const elements = new Map<string, Json>();
  for (const component of model.components ?? []) collectModelElements(component.root, elements);
  const emptyInputs: MarkerInputStates = {
    listStyleType: {},
    listStylePosition: {},
    listStyleImage: {},
  };
  const visit = (
    node: SceneNode,
    parentValues: Record<string, Json>,
    parentInputs: MarkerInputStates,
    ordinal: number,
  ): void => {
    const values = nodeValues(node, parentValues, tokens);
    const inputs = markerInputStates(node, parentInputs, tokens);
    if (referenceTag(node) === "li") {
      const element = elements.get(node.id);
      const positionInput = markerInputValue(inputs.listStylePosition, "outside");
      const position: Json = positionInput.unresolved
        ? { kind: "unresolved", reason: positionInput.unresolved }
        : {
            kind: markerKeyword(positionInput.value) === "inside" ? "inside" : "outside",
          };
      if (element) {
        element.marker = {
          position,
          content: markerContent(inputs.listStyleType, inputs.listStyleImage, ordinal),
          font: markerFont(values),
          location: LOCATION,
        };
      }
    }
    let childOrdinal = 0;
    for (const child of node.children ?? []) {
      childOrdinal += referenceTag(child) === "li" ? 1 : 0;
      visit(child, values, inputs, childOrdinal);
    }
  };
  visit(scene, {}, emptyInputs, 0);
}

export type PreparedScene = {
  scene: SceneNode;
  tokens: Json[];
  input: Json;
};

/** An element's children and then its generated boxes, the nodes a cell's target may be. */
export function sceneChildren(node: SceneNode): SceneNode[] {
  return [...(node.children ?? []), ...Object.values(node.generatedBoxes ?? {})];
}

function collectCellTargets(node: SceneNode, out: SceneNode[] = []): SceneNode[] {
  if (node.target || node.cellTarget) out.push(node);
  for (const child of sceneChildren(node)) collectCellTargets(child, out);
  return out;
}

export function prepareScene(
  scene: SceneNode,
  finalDeclaration: SceneDecl,
  tokens: Json[] = [],
  input: Json = {},
): PreparedScene {
  const copy = clone(scene);
  const targets = collectCellTargets(copy);
  if (!targets.length) throw new Error("scene has no target node");
  for (const target of targets) {
    target.style = [...(target.style ?? []), clone(finalDeclaration)];
  }
  return { scene: copy, tokens, input: { fontScale: FONT_SCALE, ...input } };
}

export function sceneArtifacts(
  prepared: PreparedScene,
  view: View,
): {
  model: Json;
  referenceHtml: string;
  baselineHtml: string;
} {
  const tokens = new Map(prepared.tokens.map((token) => [token.id, token] as const));
  const model = baseModel(prepared.scene, prepared.tokens);
  const ids = collectElementIds(prepared.scene);
  const referenceHtml = scopeIds(
    referenceHtmlNode(prepared.scene, {}, tokens, view),
    ids,
    "reference",
  );
  const baselineScene = clone(prepared.scene);
  for (const target of collectCellTargets(baselineScene)) target.style?.pop();
  const baselineHtml = scopeIds(
    referenceHtmlNode(baselineScene, {}, tokens, view),
    ids,
    "baseline",
  );
  // The reference loads the test fonts itself, under families of its own.
  const fonts = prepared.scene.fonts ?? [];
  const withFonts = (html: string) =>
    fonts.length
      ? `<style>${fonts
          .map(
            (font) =>
              `@font-face{font-family:${referenceFamily(font.family)};src:url(data:font/ttf;base64,${font.base64}) format("truetype")}`,
          )
          .join("")}</style>` +
        fonts.reduce((out, font) => out.replaceAll(font.family, referenceFamily(font.family)), html)
      : html;
  return { model, referenceHtml: withFonts(referenceHtml), baselineHtml: withFonts(baselineHtml) };
}

function collectElementIds(node: SceneNode, out: Set<string> = new Set()): Set<string> {
  const id = node.props?.id;
  if (typeof id === "string") out.add(id);
  for (const child of node.children ?? []) collectElementIds(child, out);
  return out;
}

/**
 * The target, the reference and the baseline share one page, where `url(#id)` and `#id`
 * name the first element with that id. The reference and the baseline therefore get ids of
 * their own, and so do their references to them.
 */
function scopeIds(html: string, ids: Set<string>, scope: string): string {
  let out = html;
  for (const id of ids) {
    const escaped = id.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    out = out
      .replace(new RegExp(`(id=")${escaped}(")`, "g"), `$1${id}-${scope}$2`)
      .replace(new RegExp(`(url\\(#)${escaped}(\\))`, "g"), `$1${id}-${scope}$2`)
      .replace(new RegExp(`(href=")#${escaped}(")`, "g"), `$1#${id}-${scope}$2`);
  }
  return out;
}

export function boxScene(
  options: {
    targetStyle?: SceneDecl[];
    targetText?: string;
    child?: boolean;
    targetTag?: string;
    targetRole?: string;
    parentStyle?: SceneDecl[];
  } = {},
): SceneNode {
  return {
    id: "root",
    tag: "div",
    style: [
      decl("width", length(160)),
      decl("height", length(100)),
      decl("background", color("#ffffff")),
      decl("fontSize", length(20)),
      decl("color", color("#111111")),
      decl("position", keyword("relative")),
      ...(options.parentStyle ?? []),
    ],
    children: [
      {
        id: "target",
        tag: options.targetTag ?? "div",
        role: options.targetRole,
        target: true,
        text: options.targetText ?? "Ag\nMoon",
        style: [
          decl("width", length(80)),
          decl("height", length(50)),
          decl("background", color("#dddddd")),
          decl("borderWidth", length(2)),
          decl("borderStyle", keyword("solid")),
          decl("borderColor", color("#111111")),
          ...(options.targetStyle ?? []),
        ],
        children: options.child
          ? [
              {
                id: "target-child",
                tag: "div",
                style: [
                  decl("width", length(18)),
                  decl("height", length(18)),
                  decl("background", color("#ff0000")),
                ],
              },
            ]
          : [],
      },
    ],
  };
}

// A shape scene for SVG 2 section 13 vector paint. The target carries its paint as
// markup presentation attributes, so every cell also proves the cascade winner painted
// from the model overrides the attribute instead of leaking it (SVG 2 section 6.6).
// `openPath` gives line caps visible stroke ends, `corner` gives joins and miter
// limits a sharp corner, and the default rectangle shows fill and stroke uniformly.
export function svgPaintScene(
  kind: "fill" | "stroke" | "cap" | "join" | "dash" = "fill",
): SceneNode {
  const base: Record<string, string> = { fill: "#ff0000" };
  let target: SceneNode;
  if (kind === "cap") {
    target = {
      id: "target",
      tag: "path",
      target: true,
      props: {
        d: "M 20 60 L 100 60",
        fill: "none",
        stroke: "#0000ff",
        "stroke-width": "16",
      },
      style: [],
    };
  } else if (kind === "join") {
    target = {
      id: "target",
      tag: "path",
      target: true,
      props: {
        d: "M 30 90 L 60 30 L 90 90",
        fill: "none",
        stroke: "#0000ff",
        "stroke-width": "14",
        "stroke-linejoin": "miter",
      },
      style: [],
    };
  } else if (kind === "dash" || kind === "stroke") {
    target = {
      id: "target",
      tag: "rect",
      target: true,
      props: {
        x: "20",
        y: "20",
        width: "80",
        height: "60",
        fill: "#ff0000",
        stroke: "#0000ff",
        "stroke-width": "8",
      },
      style: [],
    };
  } else {
    target = {
      id: "target",
      tag: "rect",
      target: true,
      props: { x: "20", y: "20", width: "80", height: "60", ...base },
      style: [],
    };
  }
  return {
    id: "root",
    tag: "div",
    style: [
      decl("width", length(160)),
      decl("height", length(100)),
      decl("background", color("#ffffff")),
      decl("fontSize", length(20)),
      decl("color", color("#111111")),
      decl("position", keyword("relative")),
    ],
    children: [
      {
        id: "icon",
        tag: "svg",
        props: { viewBox: "0 0 120 100" },
        style: [decl("width", length(120)), decl("height", length(100))],
        children: [target],
      },
    ],
  };
}

export function multicolScene(
  targetIsChild = false,
  targetStyle: SceneDecl[] = [],
  breakableTarget = false,
): SceneNode {
  const child = (id: string, height: number, background: string, target = false): SceneNode => ({
    id,
    tag: "div",
    target,
    style: [
      decl("height", length(height)),
      decl("background", color(background)),
      decl("breakInside", keyword("avoid")),
    ],
    children: [],
  });
  const fragmentingTarget: SceneNode = {
    id: "target",
    tag: "div",
    target: true,
    style: [decl("background", color("#0000ff"))],
    children: [
      child("target-part-a", 10, "#0000ff"),
      child("target-part-b", 12, "#0000cc"),
      child("target-part-c", 8, "#000099"),
    ],
  };
  return {
    id: "root",
    tag: "div",
    style: [decl("width", length(176)), decl("height", length(100)), decl("fontSize", length(20))],
    children: [
      {
        id: "inheritance-parent",
        tag: "div",
        style: [decl("display", keyword("contents"))],
        children: [
          {
            id: targetIsChild ? "multicol" : "target",
            tag: "div",
            target: !targetIsChild,
            style: [
              decl("width", length(170)),
              decl("background", color("#eeeeee")),
              decl("columnGap", length(10)),
              ...(targetIsChild ? [decl("columnCount", number(2))] : []),
              ...targetStyle,
            ],
            children: [
              child("a", 28, "#ff0000"),
              ...(breakableTarget && targetIsChild
                ? [fragmentingTarget]
                : [child(targetIsChild ? "target" : "b", 22, "#0000ff", targetIsChild)]),
              child("c", 18, "#008000"),
              child("d", 14, "#ff00ff"),
              child("e", 10, "#000000"),
            ],
          },
        ],
      },
    ],
  };
}

export function flexContainerScene(targetStyle: SceneDecl[] = []): SceneNode {
  return {
    id: "root",
    tag: "div",
    style: [decl("width", length(160)), decl("height", length(100)), decl("fontSize", length(20))],
    children: [
      {
        id: "target",
        tag: "div",
        target: true,
        style: [
          decl("display", keyword("flex")),
          decl("width", length(140)),
          decl("height", length(80)),
          decl("background", color("#eeeeee")),
          ...targetStyle,
        ],
        children: [
          {
            id: "a",
            tag: "div",
            style: [
              decl("width", length(24)),
              decl("height", length(24)),
              decl("background", color("#ff0000")),
            ],
          },
          {
            id: "b",
            tag: "div",
            style: [
              decl("width", length(30)),
              decl("height", length(30)),
              decl("background", color("#0000ff")),
            ],
          },
          {
            id: "c",
            tag: "div",
            style: [
              decl("width", length(20)),
              decl("height", length(20)),
              decl("background", color("#008000")),
            ],
          },
        ],
      },
    ],
  };
}

export function flexChildScene(targetStyle: SceneDecl[] = []): SceneNode {
  return {
    id: "root",
    tag: "div",
    style: [
      decl("display", keyword("flex")),
      decl("width", length(160)),
      decl("height", length(100)),
      decl("fontSize", length(20)),
      decl("background", color("#eeeeee")),
    ],
    children: [
      {
        id: "before",
        tag: "div",
        style: [
          decl("width", length(24)),
          decl("height", length(24)),
          decl("background", color("#ff0000")),
        ],
      },
      {
        id: "target",
        tag: "div",
        target: true,
        text: "Ag",
        style: [
          decl("width", length(30)),
          decl("height", length(30)),
          decl("background", color("#0000ff")),
          ...targetStyle,
        ],
      },
      {
        id: "after",
        tag: "div",
        style: [
          decl("width", length(24)),
          decl("height", length(24)),
          decl("background", color("#008000")),
        ],
      },
    ],
  };
}

export function gridScene(targetStyle: SceneDecl[] = [], targetIsChild = false): SceneNode {
  const containerStyle = [
    decl("display", keyword("grid")),
    decl("width", length(150)),
    decl("height", length(90)),
    decl("background", color("#eeeeee")),
  ];
  const childBase = [
    decl("width", length(24)),
    decl("height", length(20)),
    decl("background", color("#ff0000")),
  ];
  return {
    id: "root",
    tag: "div",
    style: [decl("width", length(160)), decl("height", length(100)), decl("fontSize", length(20))],
    children: [
      {
        id: "grid",
        tag: "div",
        target: !targetIsChild,
        style: [...containerStyle, ...(targetIsChild ? [] : targetStyle)],
        children: [
          {
            id: "target",
            tag: "div",
            target: targetIsChild,
            text: "Ag",
            style: [...childBase, ...(targetIsChild ? targetStyle : [])],
          },
          {
            id: "b",
            tag: "div",
            style: [
              decl("width", length(24)),
              decl("height", length(20)),
              decl("background", color("#0000ff")),
            ],
          },
          {
            id: "c",
            tag: "div",
            style: [
              decl("width", length(24)),
              decl("height", length(20)),
              decl("background", color("#008000")),
            ],
          },
          {
            id: "d",
            tag: "div",
            style: [
              decl("width", length(22)),
              decl("height", length(18)),
              decl("background", color("#aa00aa")),
            ],
          },
          {
            id: "e",
            tag: "div",
            style: [
              decl("width", length(20)),
              decl("height", length(18)),
              decl("background", color("#aa5500")),
            ],
          },
          {
            id: "f",
            tag: "div",
            style: [
              decl("width", length(18)),
              decl("height", length(18)),
              decl("background", color("#008888")),
            ],
          },
        ],
      },
    ],
  };
}

export function overflowScene(targetStyle: SceneDecl[] = []): SceneNode {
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
          decl("width", length(60)),
          decl("height", length(45)),
          decl("background", color("#dddddd")),
          ...targetStyle,
        ],
        children: [
          {
            id: "wide",
            tag: "div",
            style: [
              decl("width", length(110)),
              decl("height", length(80)),
              decl("background", color("#ff0000")),
            ],
          },
        ],
      },
    ],
  };
}

export function positionScene(targetStyle: SceneDecl[] = []): SceneNode {
  return {
    id: "root",
    tag: "div",
    style: [
      decl("width", length(160)),
      decl("height", length(100)),
      decl("position", keyword("relative")),
      decl("background", color("#eeeeee")),
    ],
    children: [
      {
        id: "position-spacer",
        tag: "div",
        style: [decl("width", length(1)), decl("height", length(30))],
      },
      {
        id: "target",
        tag: "div",
        target: true,
        text: "Ag",
        style: [
          decl("width", length(40)),
          decl("height", length(30)),
          decl("background", color("#0000ff")),
          decl("position", keyword("relative")),
          ...targetStyle,
        ],
      },
      {
        id: "sibling",
        tag: "div",
        style: [
          decl("width", length(40)),
          decl("height", length(30)),
          decl("background", color("#ff0000")),
          decl("position", keyword("absolute")),
          decl("top", length(15)),
          decl("left", length(20)),
        ],
      },
    ],
  };
}

export function textScene(targetStyle: SceneDecl[] = [], text = "Ag jy\nMoon lines"): SceneNode {
  return {
    id: "root",
    tag: "div",
    style: [
      decl("width", length(160)),
      decl("height", length(100)),
      decl("fontSize", length(20)),
      decl("color", color("#111111")),
    ],
    children: [
      {
        id: "target",
        tag: "div",
        target: true,
        text,
        style: [
          decl("width", length(120)),
          decl("background", color("#eeeeee")),
          decl("fontSize", length(20)),
          ...targetStyle,
        ],
      },
    ],
  };
}

export function tableScene(targetStyle: SceneDecl[] = [], targetCell = false): SceneNode {
  const cellStyle = [
    decl("borderWidth", length(2)),
    decl("borderStyle", keyword("solid")),
    decl("borderColor", color("#0000ff")),
    decl("width", length(50)),
    decl("height", length(30)),
    decl("background", color("#eeeeee")),
  ];
  return {
    id: "root",
    tag: "div",
    style: [decl("width", length(160)), decl("height", length(100)), decl("fontSize", length(20))],
    children: [
      {
        id: "table",
        tag: "table",
        target: !targetCell,
        style: [...(targetCell ? [] : targetStyle)],
        children: [
          {
            id: "row",
            tag: "tr",
            children: [
              {
                id: "target",
                tag: "td",
                target: targetCell,
                text: "Ag",
                style: [...cellStyle, ...(targetCell ? targetStyle : [])],
              },
              { id: "other", tag: "td", text: "zz", style: cellStyle },
            ],
          },
        ],
      },
    ],
  };
}

export function listScene(targetStyle: SceneDecl[] = []): SceneNode {
  return {
    id: "root",
    tag: "div",
    style: [
      decl("width", length(160)),
      decl("height", length(100)),
      decl("fontSize", length(20)),
      decl("fontFamily", keyword("serif")),
      decl("color", color("#111111")),
    ],
    children: [
      {
        id: "list",
        tag: "ul",
        style: [
          decl("marginTop", length(0)),
          decl("marginBottom", length(0)),
          decl("paddingStart", length(28)),
        ],
        children: [
          {
            id: "target",
            tag: "li",
            target: true,
            text: "Item",
            style: [decl("background", color("#eeeeee")), ...targetStyle],
          },
          {
            id: "other",
            tag: "li",
            text: "Next",
          },
        ],
      },
    ],
  };
}
