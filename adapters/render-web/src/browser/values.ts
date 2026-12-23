import { pathDataCss } from "./fills.js";

export type Json = Record<string, any>;

export declare const gradientCss: typeof import("../gradient-css.js").gradientCss;
export declare const simpleCss: typeof import("../simple-css.js").simpleCss;
export declare const elevationCss: typeof import("../elevation-css.js").elevationCss;
export declare const boxPathCss: typeof import("../box-path-css.js").boxPathCss;
export declare const symbolNode: typeof import("../symbols.js").symbolNode;
export declare const installSymbolFonts: typeof import("../symbols.js").installSymbolFonts;
export declare const nativeText: typeof import("../native-text.js").nativeText;
export declare const lineStrut: typeof import("../line-strut-css.js").lineStrut;
export declare const nativeBox: typeof import("../native-box.js").nativeBox;
export declare const edgeCutout: typeof import("../edge-cutout.js").edgeCutout;
export declare const replayCanvasFrame: typeof import("../canvas-frame.js").replayCanvasFrame;
export declare const paintDrawing: typeof import("../canvas-drawing.js").paintDrawing;
export declare const drawsChildren: typeof import("../drawing-host.js").drawsChildren;
export declare const drawingAssets: typeof import("../drawing-host.js").drawingAssets;
export declare const hostDrawing: typeof import("../drawing-host.js").hostDrawing;
export declare const readElementScroll: typeof import("../element-scroll.js").readElementScroll;
export declare const restoreElementScroll: typeof import("../element-scroll.js").restoreElementScroll;
export declare const pseudoRule: typeof import("../pseudo-rules.js").pseudoRule;
export declare const drawStrokesApart: typeof import("../apart-strokes.js").drawStrokesApart;
export declare const stackLaneGrids: typeof import("../lane-grids.js").stackLaneGrids;
export declare const growTableColumns: typeof import("../table-grow.js").growTableColumns;
export declare const trimLetterSpacingEdges: typeof import("../letter-spacing-edges.js").trimLetterSpacingEdges;
export declare const roundTextWidths: typeof import("../text-width-rounding.js").roundTextWidths;
export declare const serveItemsInOrder: typeof import("../shrink-order.js").serveItemsInOrder;
export declare const raisePaintedTopLayers: typeof import("../top-layer-paint.js").raisePaintedTopLayers;
export declare const clearGlyphRounding: typeof import("../glyph-advance-rounding.js").clearGlyphRounding;
export declare const roundGlyphAdvances: typeof import("../glyph-advance-rounding.js").roundGlyphAdvances;
export declare const magnifyLensRows: typeof import("../lens-magnification.js").magnifyLensRows;
export declare const clearInteractiveFrames: typeof import("../interactive-frame.js").clearInteractiveFrames;
export declare const frameInteractiveAreas: typeof import("../interactive-frame.js").frameInteractiveAreas;
export declare const clearDecorationLayers: typeof import("../decoration-area.js").clearDecorationLayers;
export declare const paintOnDecorationAreas: typeof import("../decoration-area.js").paintOnDecorationAreas;

export type RenderInput = {
  component?: string;
  slots?: Record<string, unknown>;
  fontScale?: number;
  presence?: "enter" | "exit" | "present";
  colorScheme?: string;
  unresolvedLabels?: boolean;
  rootFontSize?: number;
  assetBaseUrl?: string;
  /**
   * Lays out columns, breaks and column rules with the browser's own multi-column layout and
   * fragmentation, the reference dui is compared with. `false` places whole blocks by hand and
   * marks fragmentation unresolved.
   */
  nativeColumns?: boolean;
  /**
   * Puts `lineSpacing` between two lines only, as the model defines it. The default also adds
   * half of it above and below the text, which the reference pages of the generated cells expect.
   */
  spacingBetweenLines?: boolean;
};

export type StyleValues = Record<string, Json | undefined>;

export type UnresolvedIssue = {
  property?: string;
  text: string;
  reason: string;
  fontEvidence?: "unknown";
  positioningProperties?: string[];
  positioningApproximation?: "normal-flow" | "proven-scheme";
};

export type ExpressionProblem = {
  text: string;
  reason: string;
  subject: string;
};

export type RenderedElement = {
  element: HTMLElement;
  node: Json;
  parentValues: StyleValues;
  scope: RenderScope;
  label: HTMLElement;
  presenceUnproven?: boolean;
  unresolved?: UnresolvedIssue[];
  imageFallbackWidth?: number;
  imageFallbackHeight?: number;
};

export type RenderScope = {
  component: Json;
  slots: Record<string, unknown>;
  input: Required<RenderInput>;
  remoteResourceUrls?: Set<string>;
};

export type MotionRecord = {
  motion: Json;
  element: HTMLElement;
  animation: Animation;
  started: boolean;
  scope: RenderScope;
};

export const RENDERER_CSS = `
[data-dui-node]{list-style-type:none}
[data-dui-before]::before{content:attr(data-dui-before)}
[data-dui-after]::after{content:attr(data-dui-after)}
[data-dui-line-spacing]:not([data-dui-before])::before{content:"";display:table;margin-bottom:var(--dui-half-line-spacing)}
[data-dui-line-spacing]:not([data-dui-after])::after{content:"";display:table;margin-top:var(--dui-half-line-spacing)}
[data-dui-first-baseline]::before{content:"";display:inline-block;height:var(--dui-first-baseline)}
[data-dui-last-baseline]::after{content:"";display:inline-block;height:var(--dui-last-baseline);vertical-align:calc(-1 * var(--dui-last-baseline))}
[data-dui-marker-content]::marker{content:attr(data-dui-marker-content)}
[data-dui-marker-font]::marker{font-family:var(--dui-marker-font-family);font-size:var(--dui-marker-font-size);font-weight:var(--dui-marker-font-weight);font-style:var(--dui-marker-font-style);letter-spacing:var(--dui-marker-letter-spacing);line-height:var(--dui-marker-line-height);white-space:var(--dui-marker-white-space);text-transform:var(--dui-marker-text-transform);font-variant-numeric:var(--dui-marker-variant-numeric);color:var(--dui-marker-color,currentColor)}
.dui-overlay{display:grid}
.dui-overlay>*{grid-area:1/1}
.dui-placeholder{--dui-placeholder-badge-start:0px;--dui-placeholder-badge-end:0px;display:inline-block;min-width:20px;min-height:16px;max-width:100%;box-sizing:border-box;padding:1px 4px;border:1px dashed var(--dui-placeholder-border,#737373);border-radius:3px;background-color:var(--dui-placeholder-fill,#f5f5f5);background-image:repeating-linear-gradient(135deg,transparent 0,transparent 5px,var(--dui-placeholder-hatch,rgba(0,0,0,.045)) 5px,var(--dui-placeholder-hatch,rgba(0,0,0,.045)) 6px);font:11px/1.4 ui-monospace,monospace;overflow:hidden;vertical-align:baseline;position:relative}
.dui-placeholder.dui-zero-image-width{min-width:0;padding-left:0;padding-right:0;border-left-width:0;border-right-width:0}
.dui-placeholder.dui-zero-image-height{min-height:0;padding-top:0;padding-bottom:0;border-top-width:0;border-bottom-width:0}
.dui-placeholder-reason{position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%);visibility:hidden}
.dui-placeholder-content{position:absolute;inset:1px calc(4px + var(--dui-placeholder-badge-end)) 1px calc(4px + var(--dui-placeholder-badge-start));display:flex;align-items:center;justify-content:flex-start;gap:3px;min-width:0;overflow:hidden;color:var(--dui-placeholder-ink,#404040);white-space:nowrap;pointer-events:none}
.dui-placeholder-region .dui-placeholder-content{justify-content:center}
.dui-placeholder-glyph{display:inline-flex;flex:0 0 auto;align-items:center;justify-content:center;width:12px;height:12px;border:1px dashed currentColor;border-radius:999px;font-size:9px;line-height:1;opacity:.82}
.dui-placeholder-subject{display:block;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
[data-dui-node]:focus:not(.dui-unresolved){outline:none}
.dui-unresolved{outline:1px dashed #d97706;outline-offset:1px}
.dui-unresolved-layer{position:absolute;left:0;top:0;width:0;height:0;overflow:visible;pointer-events:none;z-index:2147483647}
.dui-unresolved-label{position:absolute;display:block;box-sizing:border-box;min-width:12px;padding:0 2px;border:1px dashed #d97706;border-radius:2px;color:#9a3412;background:#fff7ed;font:9px/1.3 ui-monospace,monospace;text-align:center;white-space:nowrap;pointer-events:none}
.dui-unresolved-label[hidden]{display:none}
.dui-unverified-screen{position:fixed;inset:0;box-sizing:border-box;border:2px dashed #737373;pointer-events:none;z-index:2147483647}
.dui-unverified-screen-label{position:absolute;left:0;top:0;max-width:calc(100% - 8px);box-sizing:border-box;padding:1px 6px;border:0 dashed #737373;border-width:0 1px 1px 0;color:#262626;background-color:#f5f5f5;background-image:repeating-linear-gradient(135deg,transparent 0,transparent 5px,rgba(0,0,0,.07) 5px,rgba(0,0,0,.07) 6px);font:11px/1.5 ui-monospace,monospace;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
`;

/** Diagnostic codes that make an executed screen unverified (#922 layout reads, #1001
 * never-settled combined output, #1173 script effects without interpolation). */
export const UNVERIFIED_EXECUTION_DIAGNOSTICS = new Set([
  "layout-read-unknown",
  "never-settled-time-dependent",
  "script-animation-unverified",
  "random-values-unseeded",
]);

/**
 * One whole-screen marker for a screen the model labels unverified. The observed styles stay
 * drawn; the frame and label state that the drawing is not a fact. The marker sits outside the
 * rendered tree, takes no layout space and is never hidden with the unresolved labels.
 */
export function unverifiedScreenMarker(model: Json): HTMLElement | undefined {
  const diagnostic = (model.diagnostics ?? []).find((entry: Json) =>
    UNVERIFIED_EXECUTION_DIAGNOSTICS.has(entry?.code),
  );
  if (!diagnostic) return undefined;
  const reason = String(diagnostic.code);
  const detail = typeof diagnostic.message === "string" ? diagnostic.message : "";
  const frame = document.createElement("div");
  frame.className = "dui-unverified-screen";
  frame.dataset.duiVerification = "unverified";
  frame.dataset.duiVerificationReason = reason;
  frame.setAttribute("role", "note");
  frame.setAttribute("aria-label", `Unverified screen: ${reason}`);
  if (detail) frame.setAttribute("aria-description", detail);
  const label = document.createElement("span");
  label.className = "dui-unverified-screen-label";
  label.textContent = `unverified (${reason})`;
  if (detail) label.title = detail;
  frame.append(label);
  return frame;
}

export function validLayerName(name: unknown): name is string {
  return typeof name === "string" && /^[A-Za-z_][A-Za-z0-9_-]*$/.test(name);
}

export const MODEL_ROOT_ATTRIBUTE = "data-dui-document-root";

export function documentRootScopedSelector(selector: string): string {
  let out = "";
  let quote: string | undefined;
  let escaped = false;
  for (let index = 0; index < selector.length; index += 1) {
    const char = selector[index];
    if (escaped) {
      out += char;
      escaped = false;
      continue;
    }
    if (char === "\\") {
      out += char;
      escaped = true;
      continue;
    }
    if (quote) {
      out += char;
      if (char === quote) quote = undefined;
      continue;
    }
    if (char === '"' || char === "'") {
      out += char;
      quote = char;
      continue;
    }
    if (
      char === ":" &&
      selector.startsWith("root", index + 1) &&
      !/[\w-]/.test(selector[index + 5] ?? "")
    ) {
      out += `[${MODEL_ROOT_ATTRIBUTE}]`;
      index += 4;
      continue;
    }
    out += char;
  }
  return out;
}

export function builtCustomPropertyRuleCss(rule: Json): string {
  const rawSelector = typeof rule.selector === "string" ? rule.selector.trim() : "";
  const selector = documentRootScopedSelector(rawSelector);
  if (!selector || /[{}<>]/.test(selector)) return "";
  const declarations = (rule.declarations ?? [])
    .filter((declaration: Json) => String(declaration.cssProperty ?? "").startsWith("--"))
    .map((declaration: Json) => {
      const text = typeof declaration.from?.text === "string" ? declaration.from.text.trim() : "";
      if (!text || /[{}<>]/.test(text)) return "";
      return text.endsWith(";") ? text : `${text};`;
    })
    .filter(Boolean)
    .join("");
  if (!declarations) return "";
  let css = `${selector}{${declarations}}`;
  if (validLayerName(rule.layer)) css = `@layer ${rule.layer}{${css}}`;
  for (const condition of [...(rule.when ?? [])].reverse()) {
    const query = typeof condition?.query === "string" ? condition.query.trim() : "";
    if (!query || /[{}<>]/.test(query)) return "";
    css = `@media ${query}{${css}}`;
  }
  return css;
}

export function builtCustomPropertyNames(model: Json): Set<string> {
  const names = new Set<string>();
  for (const rule of model.builtCssCascade?.rules ?? []) {
    for (const declaration of rule.declarations ?? []) {
      const name = String(declaration.cssProperty ?? "");
      if (name.startsWith("--")) names.add(name);
    }
  }
  return names;
}

export function ensureBuiltCustomPropertyCss(model: Json): void {
  const cascade = model.builtCssCascade;
  const style = document.createElement("style");
  style.id = "dui-built-custom-properties";
  const layers = (cascade?.layers ?? []).map((layer: Json) => layer.name).filter(validLayerName);
  const layerOrder = layers.length ? `@layer ${layers.join(",")};\n` : "";
  const rules = [...(cascade?.rules ?? [])]
    .sort((a: Json, b: Json) => Number(a.sourceOrder ?? 0) - Number(b.sourceOrder ?? 0))
    .map(builtCustomPropertyRuleCss)
    .filter(Boolean)
    .join("\n");
  style.textContent = layerOrder + rules;
  document.getElementById("dui-built-custom-properties")?.remove();
  document.head.prepend(style);
}

export function ensureRendererCss(): void {
  if (document.getElementById("dui-render-web-css")) return;
  const style = document.createElement("style");
  style.id = "dui-render-web-css";
  style.textContent = RENDERER_CSS;
  document.head.append(style);
}

export const INHERITED_PROPERTIES = new Set([
  "borderCollapse",
  "borderSpacing",
  "color",
  // CSS Fonts 4: every input composing these union maps is inherited.
  "fontFeatures",
  "fontVariationAxes",
  "fontFamily",
  "fontSize",
  "fontStyle",
  "fontWeight",
  "letterSpacing",
  "lineHeight",
  "lineBreakStrategy",
  // CSS Overflow 4 §block-ellipsis: Inherited: yes.
  "blockEllipsis",
  "overflowWrap",
  // CSS Scrollbars 1 §2: Inherited: yes.
  "scrollbarColor",
  "textAlign",
  "textIndent",
  "textUnderlineOffset",
  "textUnderlinePosition",
  "textDecorationSkipInk",
  "textTransform",
  "whiteSpace",
  "wordBreak",
  "writingDirection",
  // CSS Writing Modes 4 §3.1: Inherited: yes.
  "writingMode",
  // Native text properties the model marks inherited (docs/en/source-model.md).
  "leadingDistribution",
  "minLineBoxHeight",
  "maxLineBoxHeight",
  "lineHeightMultiple",
  "paragraphSpacing",
  "glyphScaleX",
  "glyphSkewX",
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
  "pathMarkerStart",
  "pathMarkerMid",
  "pathMarkerEnd",
]);

export const FONT_RELATIVE_INHERITED_PROPERTIES = new Set([
  "fontSize",
  "lineHeight",
  "letterSpacing",
  "wordSpacing",
  "textStrokeWidth",
  "tabSize",
  "textIndent",
  "textDecorationThickness",
  "textUnderlineOffset",
  // Expansion computes these absolute before inheritance; a still-symbolic entry in a
  // partially expanded model must not silently resolve against the wrong font here.
  "strokeWidth",
  "strokeDashArray",
  "strokeDashOffset",
]);

export const FONT_RELATIVE_UNITS = new Set([
  "em",
  "percent",
  "ch",
  "ex",
  "cap",
  "ic",
  "lh",
  "rlh",
  "rex",
  "rch",
  "rcap",
  "ric",
]);

export function isFontRelativeValue(value: Json | undefined): boolean {
  if (!value || typeof value !== "object") return false;
  if (value.kind === "length") return FONT_RELATIVE_UNITS.has(String(value.unit));
  if (value.kind === "clamp") {
    return (
      FONT_RELATIVE_UNITS.has(String(value.min?.unit)) ||
      FONT_RELATIVE_UNITS.has(String(value.preferred?.unit)) ||
      FONT_RELATIVE_UNITS.has(String(value.max?.unit))
    );
  }
  if (value.kind === "dashPattern") {
    return ((value.dashes ?? []) as Json[]).some((dash) =>
      lengthTerms(dash).some((term) => FONT_RELATIVE_UNITS.has(String(term?.unit))),
    );
  }
  return false;
}

export const LENGTH_PROPERTIES = new Set([
  "gridColumnMinimum",
  "flexBasis",
  "rowGap",
  "columnGap",
  "gap",
  "paddingTop",
  "paddingBottom",
  "paddingStart",
  "paddingEnd",
  "marginTop",
  "marginBottom",
  "marginStart",
  "marginEnd",
  "width",
  "height",
  "minWidth",
  "maxWidth",
  "minHeight",
  "maxHeight",
  "fontSize",
  "letterSpacing",
  "borderRadius",
  "borderWidth",
  "transformOriginX",
  "transformOriginY",
  "lineSpacing",
  "top",
  "right",
  "bottom",
  "left",
  "dotRadius",
  "tileWidth",
  "tileHeight",
  "shadowX",
  "shadowY",
  "shadowBlur",
  "shadowSpread",
  "borderTopLeftRadius",
  "borderTopLeftRadiusY",
  "borderTopRightRadius",
  "borderTopRightRadiusY",
  "borderBottomRightRadius",
  "borderBottomRightRadiusY",
  "borderBottomLeftRadius",
  "borderBottomLeftRadiusY",
  "borderTopWidth",
  "borderRightWidth",
  "borderBottomWidth",
  "borderLeftWidth",
  "outlineWidth",
  "outlineOffset",
  "backdropBlur",
  "lineHeight",
  "fontOpticalSize",
  "tabSize",
  "textIndent",
  "textDecorationThickness",
  "textUnderlineOffset",
  "wordSpacing",
]);

export function normalizeInput(input: RenderInput | undefined): Required<RenderInput> {
  return {
    component: input?.component ?? "",
    slots: input?.slots ?? {},
    fontScale: input?.fontScale ?? 1,
    presence: input?.presence ?? "present",
    colorScheme: input?.colorScheme ?? "",
    unresolvedLabels: input?.unresolvedLabels !== false,
    rootFontSize: input?.rootFontSize ?? 16,
    assetBaseUrl: input?.assetBaseUrl ?? "",
    nativeColumns: input?.nativeColumns !== false,
    spacingBetweenLines: input?.spacingBetweenLines === true,
  };
}

export function isObject(value: unknown): value is Json {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function lookupPath(value: unknown, path: string[] | undefined): unknown {
  let current = value;
  for (const segment of path ?? []) {
    if (!isObject(current) && !Array.isArray(current)) return undefined;
    current = (current as Record<string, unknown>)[segment];
  }
  return current;
}

export function deepEqual(left: unknown, right: unknown): boolean {
  return JSON.stringify(left) === JSON.stringify(right);
}

/** The lengths a length adds up: a sum of several units has `sum`, any other is itself. */
export function lengthTerms(length: Json | undefined): (Json | undefined)[] {
  return Array.isArray(length?.sum) ? (length.sum as Json[]) : [length];
}

/**
 * Whether the viewport is at least (`min-width`) or at most (`max-width`) a length, as a
 * media query asks it: relative units come from the initial font size, not the root's.
 */
export function viewportMeets(
  feature: "min-width" | "max-width",
  length: Json,
  input: Required<RenderInput>,
): boolean {
  return window.matchMedia(`(${feature}: ${lengthCss(length, input)})`).matches;
}

export function lengthCss(length: Json, input: Required<RenderInput>): string {
  if (Array.isArray(length?.sum))
    return `calc(${lengthTerms(length)
      .map((term) => lengthCss(term as Json, input))
      .join(" + ")})`;
  const value = Number(length?.value ?? 0);
  switch (length?.unit) {
    case "percent":
      return `${value}%`;
    case "dp":
      return `${value}px`;
    case "sp":
      return `${value * input.fontScale}px`;
    default:
      return `${value}${String(length?.unit ?? "px")}`;
  }
}

export function clampCss(value: Json, input: Required<RenderInput>): string {
  return `clamp(${lengthCss(value.min, input)}, ${lengthCss(value.preferred, input)}, ${lengthCss(value.max, input)})`;
}

export function lengthExpressionCss(
  expression: Json | undefined,
  input: Required<RenderInput>,
): string | undefined {
  if (!expression) return undefined;
  switch (expression.kind) {
    case "dimension":
      return lengthCss(expression, input);
    case "number":
      return String(expression.value);
    case "sum": {
      const terms = (expression.terms ?? [])
        .map((term: Json) => lengthExpressionCss(term, input))
        .filter(Boolean);
      return terms.length ? `calc(${terms.join(" + ")})` : undefined;
    }
    case "negate": {
      const inner = lengthExpressionCss(expression.value, input);
      return inner === undefined ? undefined : `calc(-1 * ${inner})`;
    }
    case "product": {
      const factors = (expression.factors ?? [])
        .map((factor: Json) => lengthExpressionCss(factor, input))
        .filter(Boolean);
      return factors.length ? `calc(${factors.join(" * ")})` : undefined;
    }
    case "invert": {
      const inner = lengthExpressionCss(expression.value, input);
      return inner === undefined ? undefined : `calc(1 / ${inner})`;
    }
    case "min":
    case "max": {
      const values = (expression.values ?? [])
        .map((value: Json) => lengthExpressionCss(value, input))
        .filter(Boolean);
      return values.length ? `${expression.kind}(${values.join(", ")})` : undefined;
    }
    case "clamp": {
      const min = lengthExpressionCss(expression.min, input);
      const preferred = lengthExpressionCss(expression.preferred, input);
      const max = lengthExpressionCss(expression.max, input);
      return min && preferred && max ? `clamp(${min}, ${preferred}, ${max})` : undefined;
    }
    default:
      return undefined;
  }
}

export function borderSpacingCss(
  value: Json | undefined,
  input: Required<RenderInput>,
): string | undefined {
  if (!value || value.kind !== "borderSpacing") return undefined;
  const horizontal = lengthExpressionCss(value.horizontal, input);
  const vertical = lengthExpressionCss(value.vertical, input);
  if (!horizontal || !vertical) return undefined;
  return horizontal === vertical ? horizontal : `${horizontal} ${vertical}`;
}

export function scalarCss(
  value: Json | undefined,
  input: Required<RenderInput>,
): string | undefined {
  if (!value) return undefined;
  if (value.kind === "length") return lengthCss(value, input);
  if (value.kind === "lengthExpression") return lengthExpressionCss(value.expression, input);
  if (value.kind === "clamp") return clampCss(value, input);
  if (value.kind === "number") return String(value.value);
  if (value.kind === "color") return String(value.css ?? value.value);
  if (value.kind === "keyword") return String(value.value);
  if (value.kind === "cssText") return String(value.value);
  // One path in user units: the SVG 2 `d` property.
  const [clip, ...rest] = value.kind === "clipShape" ? (value.clips ?? []) : [];
  if (clip?.shape?.path && !clip.referenceBox && rest.length === 0)
    return `path("${pathDataCss(clip.shape.path.segments ?? [])}")`;
  return undefined;
}

/** A `vectorViewBox` is the `viewBox` attribute of the drawing (SVG 2 §8.6). */
export function applyVectorViewBox(
  element: Element,
  value: Json | undefined,
  unresolved: UnresolvedIssue[],
): void {
  if (!value || (value.kind === "keyword" && value.value === "none")) return;
  const rect = value.kind === "clipShape" ? value.clips?.[0]?.shape?.xywh : undefined;
  const parts = rect && [rect.x, rect.y, rect.width, rect.height];
  if (parts?.every((part: Json) => part?.unit === "px"))
    element.setAttribute("viewBox", parts.map((part: Json) => part.value).join(" "));
  else
    unresolved.push({
      property: "vectorViewBox",
      text: JSON.stringify(value),
      reason: "the view box is not one rectangle in user units",
    });
}

export function keywordCss(value: Json | undefined): string | undefined {
  return value?.kind === "keyword" ? String(value.value) : undefined;
}
