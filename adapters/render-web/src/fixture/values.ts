// The scene types, views and stages of the cells, and the CSS of single values the
// reference writes. Nothing here reads the adapter (`src/browser/`).
import type { Json } from "../cells.js";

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
  /**
   * Declarations only the baseline draws, for a value Chrome draws as every other: the
   * baseline shows what an effect would look like, so that the cell still proves its scene
   * shows the effect.
   */
  baselineStyle?: SceneDecl[];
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
export const CELL_FONT_METRICS: Record<string, { ascent: number; descent: number }> = {
  DuiCellBoxes: { ascent: 0.9, descent: 0.1 },
};

/**
 * The font-relative lengths, in ems, of the test fonts of scripts/generate-cell-fonts.py:
 * the advance of `0` (`ch`) and of 水 (`ic`), the x-height (`ex`) and the cap height (`cap`).
 */
export const CELL_FONT_LENGTHS: Record<string, Record<string, number>> = {
  DuiCellOptical: { em: 1, ch: 0.6, ic: 1, ex: 0.5, cap: 0.7 },
};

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
  rch: 2,
  rex: 2,
  rcap: 2,
  ric: 2,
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
export function filtersText(value: Json, view: View): string | undefined {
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

export function keywordOf(value: Json | undefined): string | undefined {
  return value?.kind === "keyword" ? String(value.value) : undefined;
}

/**
 * The CSS side of a model start or end spacing. The model's start and end are the left and
 * right sides, ordered by the direction, in every writing mode (source model, spacing
 * sides); in a horizontal writing mode those are the CSS inline sides.
 */
export function startEndSide(prefix: string, start: boolean, values: Record<string, Json>): string {
  const mode = keywordOf(values.writingMode);
  if (mode === undefined || mode === "horizontal-tb")
    return `${prefix}-inline-${start ? "start" : "end"}`;
  const rtl = keywordOf(values.writingDirection) === "rtl";
  return `${prefix}-${start !== rtl ? "left" : "right"}`;
}

export function push(css: string[], property: string, value: string | undefined): void {
  if (value !== undefined && value !== "") css.push(`${property}: ${value}`);
}

export function pushLength(
  css: string[],
  property: string,
  modelProperty: string,
  value: Json | undefined,
  view: View,
): void {
  void modelProperty;
  push(css, property, scalarCss(value, view));
}

export function pushNumber(css: string[], property: string, value: Json | undefined): void {
  if (value?.kind === "number") push(css, property, String(value.value));
}

export function pushColor(css: string[], property: string, value: Json | undefined): void {
  if (value?.kind === "color") push(css, property, String(value.css ?? value.value));
}

export function pushKeyword(css: string[], property: string, value: Json | undefined): void {
  const keywordValue = keywordOf(value);
  if (keywordValue !== undefined) push(css, property, keywordValue);
}

/** One declaration the reference writes, with what each family of properties reads. */
export type ReferenceCase = {
  property: string;
  value: Json;
  view: View;
  allValues: Record<string, Json>;
  tag: string;
  css: string[];
  /** The value as one CSS value, where it is one. */
  scalar: string | undefined;
  /** The keyword of a keyword value. */
  keywordValue: string | undefined;
};
