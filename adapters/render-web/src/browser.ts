type Json = Record<string, any>;

declare const gradientCss: typeof import("./gradient-css.js").gradientCss;
declare const simpleCss: typeof import("./simple-css.js").simpleCss;
declare const elevationCss: typeof import("./elevation-css.js").elevationCss;
declare const boxPathCss: typeof import("./box-path-css.js").boxPathCss;
declare const symbolNode: typeof import("./symbols.js").symbolNode;
declare const installSymbolFonts: typeof import("./symbols.js").installSymbolFonts;
declare const nativeText: typeof import("./native-text.js").nativeText;
declare const lineStrut: typeof import("./line-strut-css.js").lineStrut;
declare const nativeBox: typeof import("./native-box.js").nativeBox;
declare const edgeCutout: typeof import("./edge-cutout.js").edgeCutout;
declare const replayCanvasFrame: typeof import("./canvas-frame.js").replayCanvasFrame;
declare const paintDrawing: typeof import("./canvas-drawing.js").paintDrawing;
declare const drawsChildren: typeof import("./drawing-host.js").drawsChildren;
declare const drawingAssets: typeof import("./drawing-host.js").drawingAssets;
declare const hostDrawing: typeof import("./drawing-host.js").hostDrawing;
declare const readElementScroll: typeof import("./element-scroll.js").readElementScroll;
declare const restoreElementScroll: typeof import("./element-scroll.js").restoreElementScroll;
declare const pseudoRule: typeof import("./pseudo-rules.js").pseudoRule;
declare const drawStrokesApart: typeof import("./apart-strokes.js").drawStrokesApart;
declare const stackLaneGrids: typeof import("./lane-grids.js").stackLaneGrids;
declare const growTableColumns: typeof import("./table-grow.js").growTableColumns;

type RenderInput = {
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

type StyleValues = Record<string, Json | undefined>;

type UnresolvedIssue = {
  property?: string;
  text: string;
  reason: string;
  fontEvidence?: "unknown";
  positioningProperties?: string[];
  positioningApproximation?: "normal-flow" | "proven-scheme";
};

type ExpressionProblem = {
  text: string;
  reason: string;
  subject: string;
};

type RenderedElement = {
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

type RenderScope = {
  component: Json;
  slots: Record<string, unknown>;
  input: Required<RenderInput>;
  remoteResourceUrls?: Set<string>;
};

type MotionRecord = {
  motion: Json;
  element: HTMLElement;
  animation: Animation;
  started: boolean;
  scope: RenderScope;
};

const RENDERER_CSS = `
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
const UNVERIFIED_EXECUTION_DIAGNOSTICS = new Set([
  "layout-read-unknown",
  "never-settled-time-dependent",
  "script-animation-unverified",
]);

/**
 * One whole-screen marker for a screen the model labels unverified. The observed styles stay
 * drawn; the frame and label state that the drawing is not a fact. The marker sits outside the
 * rendered tree, takes no layout space and is never hidden with the unresolved labels.
 */
function unverifiedScreenMarker(model: Json): HTMLElement | undefined {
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

function validLayerName(name: unknown): name is string {
  return typeof name === "string" && /^[A-Za-z_][A-Za-z0-9_-]*$/.test(name);
}

const MODEL_ROOT_ATTRIBUTE = "data-dui-document-root";

function documentRootScopedSelector(selector: string): string {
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

function builtCustomPropertyRuleCss(rule: Json): string {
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

function builtCustomPropertyNames(model: Json): Set<string> {
  const names = new Set<string>();
  for (const rule of model.builtCssCascade?.rules ?? []) {
    for (const declaration of rule.declarations ?? []) {
      const name = String(declaration.cssProperty ?? "");
      if (name.startsWith("--")) names.add(name);
    }
  }
  return names;
}

function ensureBuiltCustomPropertyCss(model: Json): void {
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

function ensureRendererCss(): void {
  if (document.getElementById("dui-render-web-css")) return;
  const style = document.createElement("style");
  style.id = "dui-render-web-css";
  style.textContent = RENDERER_CSS;
  document.head.append(style);
}

const INHERITED_PROPERTIES = new Set([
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

const FONT_RELATIVE_INHERITED_PROPERTIES = new Set([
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

const FONT_RELATIVE_UNITS = new Set([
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

function isFontRelativeValue(value: Json | undefined): boolean {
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

const LENGTH_PROPERTIES = new Set([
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

function normalizeInput(input: RenderInput | undefined): Required<RenderInput> {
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

function isObject(value: unknown): value is Json {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function lookupPath(value: unknown, path: string[] | undefined): unknown {
  let current = value;
  for (const segment of path ?? []) {
    if (!isObject(current) && !Array.isArray(current)) return undefined;
    current = (current as Record<string, unknown>)[segment];
  }
  return current;
}

function deepEqual(left: unknown, right: unknown): boolean {
  return JSON.stringify(left) === JSON.stringify(right);
}

/** The lengths a length adds up: a sum of several units has `sum`, any other is itself. */
function lengthTerms(length: Json | undefined): (Json | undefined)[] {
  return Array.isArray(length?.sum) ? (length.sum as Json[]) : [length];
}

/**
 * Whether the viewport is at least (`min-width`) or at most (`max-width`) a length, as a
 * media query asks it: relative units come from the initial font size, not the root's.
 */
function viewportMeets(
  feature: "min-width" | "max-width",
  length: Json,
  input: Required<RenderInput>,
): boolean {
  return window.matchMedia(`(${feature}: ${lengthCss(length, input)})`).matches;
}

function lengthCss(length: Json, input: Required<RenderInput>): string {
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

function clampCss(value: Json, input: Required<RenderInput>): string {
  return `clamp(${lengthCss(value.min, input)}, ${lengthCss(value.preferred, input)}, ${lengthCss(value.max, input)})`;
}

function lengthExpressionCss(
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

function borderSpacingCss(
  value: Json | undefined,
  input: Required<RenderInput>,
): string | undefined {
  if (!value || value.kind !== "borderSpacing") return undefined;
  const horizontal = lengthExpressionCss(value.horizontal, input);
  const vertical = lengthExpressionCss(value.vertical, input);
  if (!horizontal || !vertical) return undefined;
  return horizontal === vertical ? horizontal : `${horizontal} ${vertical}`;
}

function scalarCss(value: Json | undefined, input: Required<RenderInput>): string | undefined {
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
function applyVectorViewBox(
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

function keywordCss(value: Json | undefined): string | undefined {
  return value?.kind === "keyword" ? String(value.value) : undefined;
}

function evaluateExpr(expr: Json | undefined, scope: RenderScope): unknown {
  if (!expr) return undefined;
  switch (expr.kind) {
    case "literal":
      return expr.value;
    case "undefined":
      return undefined;
    case "slot": {
      const slot = scope.component.slots?.find((entry: Json) => entry.id === expr.slot);
      const direct = scope.slots[expr.slot] ?? (slot?.name ? scope.slots[slot.name] : undefined);
      const initial = direct !== undefined ? direct : evaluateExpr(slot?.initial, scope);
      return lookupPath(initial, expr.path);
    }
    case "context": {
      return lookupPath(scope.slots[expr.context], expr.path);
    }
    case "array":
      return (expr.items ?? []).map((item: Json) => evaluateExpr(item, scope));
    case "object": {
      const out: Record<string, unknown> = {};
      for (const [key, value] of Object.entries(expr.properties ?? {})) {
        out[key] = evaluateExpr(value as Json, scope);
      }
      return out;
    }
    case "record": {
      const base = expr.base ? evaluateExpr(expr.base, scope) : {};
      const out: Record<string, unknown> = isObject(base) ? { ...base } : {};
      for (const [key, value] of Object.entries(expr.fields ?? {})) {
        out[key] = evaluateExpr(value as Json, scope);
      }
      return out;
    }
    case "index":
    case "optionalIndex": {
      const object = evaluateExpr(expr.object, scope) as Record<string, unknown> | undefined;
      const key = evaluateExpr(expr.key, scope);
      if ((object === null || object === undefined) && expr.kind === "optionalIndex")
        return undefined;
      return object?.[String(key)];
    }
    case "conditional":
      return evaluateExpr(
        evaluateExpr(expr.condition, scope) ? expr.consequent : expr.alternate,
        scope,
      );
    case "unary": {
      const value = evaluateExpr(expr.value, scope);
      if (expr.operator === "!") return !value;
      if (expr.operator === "-") return -Number(value);
      if (expr.operator === "+") return +Number(value);
      return undefined;
    }
    case "binary": {
      const left = evaluateExpr(expr.left, scope) as any;
      const right = evaluateExpr(expr.right, scope) as any;
      switch (expr.operator) {
        case "===":
          return left === right;
        case "!==":
          return left !== right;
        case "==":
          return left == right;
        case "!=":
          return left != right;
        case "<":
          return left < right;
        case "<=":
          return left <= right;
        case ">":
          return left > right;
        case ">=":
          return left >= right;
        case "+":
          return left + right;
        case "-":
          return left - right;
        case "*":
          return left * right;
        case "/":
          return left / right;
        case "%":
          return left % right;
        case "&&":
          return left && right;
        case "||":
          return left || right;
        default:
          return undefined;
      }
    }
    case "viewportMatches": {
      return (
        (!expr.minWidth || viewportMeets("min-width", expr.minWidth, scope.input)) &&
        (!expr.maxWidth || viewportMeets("max-width", expr.maxWidth, scope.input))
      );
    }
    case "nodeValue":
    case "template":
      return undefined;
    case "opaque":
    default:
      return undefined;
  }
}

const RESOLVABLE_EXPRESSION_KINDS = new Set([
  "literal",
  "undefined",
  "slot",
  "context",
  "array",
  "object",
  "record",
  "index",
  "optionalIndex",
  "conditional",
  "unary",
  "binary",
  "viewportMatches",
]);

function expressionProblem(expr: Json | undefined): ExpressionProblem | undefined {
  if (!expr || RESOLVABLE_EXPRESSION_KINDS.has(String(expr.kind))) return undefined;
  let subject = "expression";
  switch (expr.kind) {
    case "template":
    case "renderFunction":
      subject = "render";
      break;
    case "nodeValue":
      subject = "element";
      break;
    case "function":
    case "call":
    case "program":
      subject = "function";
      break;
    case "registryClass":
    case "cva":
    case "tailwindMerge":
      subject = "class";
      break;
    case "staticAsset":
      subject = "static asset";
      break;
    case "viewportMedia":
    case "viewportWidth":
    case "viewportHeight":
      subject = "viewport";
      break;
    case "project":
    case "selectRows":
    case "entries":
    case "mapPairs":
    case "item":
    case "binding":
    case "builtin":
      subject = "value";
      break;
  }
  const text = typeof expr.text === "string" && expr.text ? expr.text : `${subject} expression`;
  return {
    text,
    reason: `${text} - unproven: the expression cannot be proven from the extracted facts`,
    subject,
  };
}

function placeholderLabel(subject: string): string {
  return `? ${subject}`;
}

function addPlaceholderDiagnostics(element: HTMLElement, reason: string): void {
  for (const attribute of ["title", "aria-description"] as const) {
    const existing = element.getAttribute(attribute);
    if (!existing) element.setAttribute(attribute, reason);
    else if (!existing.split("\n").includes(reason))
      element.setAttribute(attribute, `${existing}\n${reason}`);
  }
}

function textOnlyElement(element: HTMLElement): boolean {
  return (
    element instanceof HTMLOptionElement ||
    (element.namespaceURI === "http://www.w3.org/2000/svg" &&
      (element.localName === "text" || element.localName === "tspan"))
  );
}

function interactionActive(kind: string, element: HTMLElement): boolean {
  if (kind === "hover") return element.matches(":hover");
  if (kind === "focus") return element.matches(":focus") || element.matches(":focus-within");
  if (kind === "pressed") return element.matches(":active");
  if (kind === "disabled") return element.matches(":disabled");
  return false;
}

/** The declarations of `node` that style its selected text, as an element of their own. */
function highlightStyle(node: Json, scope: RenderScope): Json | undefined {
  const style = (node.style ?? []).flatMap((declaration: Json) => {
    const when = declaration.when as Json | undefined;
    if (when?.highlight !== "selection") return [];
    const { highlight: _, ...rest } = when;
    const condition = Object.keys(rest).length > 0 ? rest : undefined;
    if (!conditionActive(condition, document.body, scope)) return [];
    return [{ ...declaration, when: condition }];
  });
  return style.length > 0 ? { kind: "element", tag: "span", style } : undefined;
}

/** The UTF-16 index of UTF-8 byte `offset` in `text`, on a character boundary. */
function utf16Index(text: string, offset: number): number {
  let bytes = 0;
  let index = 0;
  for (const ch of text) {
    if (bytes >= offset) break;
    const point = ch.codePointAt(0) ?? 0;
    bytes += point < 0x80 ? 1 : point < 0x800 ? 2 : point < 0x10000 ? 3 : 4;
    index += ch.length;
  }
  return index;
}

/** Selects the text the model's selected-text state names, with a DOM `Range`. */
function selectModelText(selection: Json | undefined, textNodes: Map<string, Text>): void {
  if (!selection) return;
  const start = textNodes.get(selection.start?.node);
  const end = textNodes.get(selection.end?.node);
  if (!start || !end) return;
  const range = document.createRange();
  range.setStart(start, utf16Index(start.data, Number(selection.start.offset)));
  range.setEnd(end, utf16Index(end.data, Number(selection.end.offset)));
  const selected = window.getSelection();
  selected?.removeAllRanges();
  selected?.addRange(range);
}

function conditionActive(
  condition: Json | undefined,
  element: HTMLElement,
  scope: RenderScope,
): boolean {
  if (!condition) return true;
  // A highlight style applies to the selected text, through a `::selection` rule, never to
  // the element itself.
  if (condition.highlight) return false;
  if (condition.minWidth && !viewportMeets("min-width", condition.minWidth, scope.input))
    return false;
  if (condition.maxWidth && !viewportMeets("max-width", condition.maxWidth, scope.input))
    return false;
  if (condition.interaction && !interactionActive(condition.interaction, element)) return false;
  if (condition.colorScheme) {
    const forced = (scope.input as { colorScheme?: string }).colorScheme;
    const dark = forced === "dark";
    if ((condition.colorScheme === "dark") !== dark) return false;
  }
  if (condition.expr) {
    const value = evaluateExpr(condition.expr, scope);
    if ("equals" in condition && condition.equals !== undefined) {
      if (!deepEqual(value, condition.equals)) return false;
    } else if (!value) {
      return false;
    }
  }
  return true;
}

const LOCAL_EVALUATION_UNKNOWN_REASON =
  "CSS value after custom-property substitution requires unsupported evaluation";

// The renderer itself runs in the reference browser. A declaration can be a proven cascade
// winner while dui's local evaluator lacks part of the CSS Values grammar (for example a
// mixed-unit calc). When the browser accepts that exact substituted longhand text as a width,
// using it here is not a guess: the browser evaluates the same grammar it uses for the oracle.
// The declaration remains in the unresolved evidence; this only prevents the visual fallback
// from inventing a different size. Values whose cascade winner is unproven never reach this path.
function browserSupportedLengthText(text: unknown): string | undefined {
  if (typeof text !== "string") return undefined;
  const trimmed = text.trim();
  if (!trimmed || trimmed.length > 1000 || /[:;{}<>]/.test(trimmed)) return undefined;
  return CSS.supports("width", trimmed) ? trimmed : undefined;
}

function cssCustomPropertyText(text: unknown, customProperties: Set<string>): string | undefined {
  if (typeof text !== "string" || !text.includes("var(") || text.length > 1000) return undefined;
  if (/[:;{}<>]/.test(text)) return undefined;
  const references = [...text.matchAll(/var\(\s*(--[-A-Za-z0-9_]+)/g)].map((match) => match[1]);
  if (!references.length || references.some((name) => !customProperties.has(name)))
    return undefined;
  return text;
}

function splitCssComponents(text: string): string[] {
  const parts: string[] = [];
  let start = 0;
  let depth = 0;
  let quote = "";
  for (let index = 0; index < text.length; index += 1) {
    const character = text[index];
    if (quote) {
      if (character === "\\") index += 1;
      else if (character === quote) quote = "";
      continue;
    }
    if (character === '"' || character === "'") {
      quote = character;
    } else if (character === "(" || character === "[") {
      depth += 1;
    } else if (character === ")" || character === "]") {
      depth = Math.max(0, depth - 1);
    } else if (/\s/.test(character) && depth === 0) {
      if (index > start) parts.push(text.slice(start, index));
      while (index + 1 < text.length && /\s/.test(text[index + 1])) index += 1;
      start = index + 1;
    }
  }
  if (text.length > start) parts.push(text.slice(start));
  return parts;
}

function sourceCssPropertyName(text: unknown): string | undefined {
  if (typeof text !== "string") return undefined;
  return /^\s*(--[-A-Za-z0-9_]+|[-A-Za-z]+)\s*:/.exec(text)?.[1];
}

function sourceCssValueText(text: unknown): string | undefined {
  if (typeof text !== "string") return undefined;
  const match = /^\s*(?:--[-A-Za-z0-9_]+|[-A-Za-z]+)\s*:\s*([\s\S]*?)\s*;?\s*$/.exec(text);
  const value = match?.[1];
  return value && !value.includes(";") ? value : undefined;
}

function shorthandCssTextForProperty(property: string, text: string, sourceText: unknown): string {
  const source = sourceCssPropertyName(sourceText);
  const parts = splitCssComponents(text);
  if (!source || parts.length < 2) return text;
  const second = parts[1] ?? parts[0];
  if (source === "margin-inline" || source === "padding-inline" || source === "inset-inline") {
    if (property.endsWith("Start") || property === "left") return parts[0];
    if (property.endsWith("End") || property === "right") return second;
  }
  if (source === "margin-block" || source === "padding-block" || source === "inset-block") {
    if (property === "marginTop" || property === "paddingTop" || property === "top")
      return parts[0];
    if (property === "marginBottom" || property === "paddingBottom" || property === "bottom")
      return second;
  }
  if (source === "overflow") {
    if (property === "overflowX") return parts[0];
    if (property === "overflowY") return second;
  }
  if (source === "gap" || source === "grid-gap") {
    if (property === "rowGap") return parts[0];
    if (property === "columnGap") return second;
  }
  return text;
}

function resolveStyleValue(
  value: Json,
  property: string,
  parentValues: StyleValues,
  tokens: Map<string, Json>,
  depth = 0,
  customProperties: Set<string> = new Set(),
  sourceText?: unknown,
): { value?: Json; unresolved?: Json } {
  if (value.kind === "unresolved") {
    let text = cssCustomPropertyText(value.text, customProperties);
    if (!text && typeof value.text === "string" && !sourceCssPropertyName(value.text)) {
      text = cssCustomPropertyText(sourceCssValueText(sourceText), customProperties);
    }
    if (!text && value.reason === LOCAL_EVALUATION_UNKNOWN_REASON) {
      text = browserSupportedLengthText(
        shorthandCssTextForProperty(property, String(value.text ?? ""), sourceText),
      );
    }
    if (text && LENGTH_PROPERTIES.has(property))
      return {
        value: {
          kind: "cssText",
          value: shorthandCssTextForProperty(property, text, sourceText),
        },
        unresolved: value,
      };
    return { unresolved: value };
  }
  if (depth > 8)
    return {
      unresolved: {
        kind: "unresolved",
        text: property,
        reason: "token recursion",
      },
    };
  if (value.kind === "token") {
    const resolved = value.resolved ?? tokens.get(value.token)?.value;
    if (!resolved)
      return {
        unresolved: {
          kind: "unresolved",
          text: value.token,
          reason: "missing token",
        },
      };
    return resolveStyleValue(
      resolved,
      property,
      parentValues,
      tokens,
      depth + 1,
      customProperties,
      sourceText,
    );
  }
  if (value.kind === "keyword" && value.value === "inherit") {
    const inherited = parentValues[property];
    if (inherited) {
      if (FONT_RELATIVE_INHERITED_PROPERTIES.has(property) && isFontRelativeValue(inherited)) {
        return { value };
      }
      return { value: inherited };
    }
    return {
      value,
      unresolved: {
        ...value,
        reason: "no proven inherited value; using the parent's used fallback",
      },
    };
  }
  return { value };
}

const MODELED_LIST_MARKER_PROPERTIES = new Set([
  "listStyleType",
  "listStylePosition",
  "listStyleImage",
]);

function computeStyleValues(
  node: Json,
  element: HTMLElement,
  parentValues: StyleValues,
  scope: RenderScope,
  tokens: Map<string, Json>,
  customProperties: Set<string>,
  layoutReadUnknown: boolean,
): {
  values: StyleValues;
  unresolved: UnresolvedIssue[];
  positioningUnknown: Map<string, UnresolvedIssue>;
} {
  const values: StyleValues = {};
  for (const property of INHERITED_PROPERTIES) {
    const inherited = parentValues[property];
    if (!inherited) continue;
    if (FONT_RELATIVE_INHERITED_PROPERTIES.has(property) && isFontRelativeValue(inherited)) {
      continue;
    }
    values[property] = inherited;
  }
  const unresolved: UnresolvedIssue[] = [];
  const positioningUnknown = new Map<string, UnresolvedIssue>();
  for (const declaration of node.style ?? []) {
    if (MODELED_LIST_MARKER_PROPERTIES.has(String(declaration.property))) continue;
    // The browser gives a control its border and background itself, and draws the native look
    // only while no other style sheet does.
    if (
      declaration.from?.syntax === "userAgent" &&
      ["INPUT", "BUTTON", "PROGRESS"].includes(element.tagName) &&
      /^(border|background)/.test(String(declaration.property))
    )
      continue;
    if (!conditionActive(declaration.when, element, scope)) continue;
    const resolved = resolveStyleValue(
      declaration.value,
      declaration.property,
      parentValues,
      tokens,
      0,
      customProperties,
      declaration.from?.text,
    );
    let issue: UnresolvedIssue | undefined;
    if (resolved.unresolved) {
      issue = {
        property: String(declaration.property),
        text: String(resolved.unresolved.text ?? declaration.property),
        reason: String(resolved.unresolved.reason ?? "unresolved"),
      };
      unresolved.push(issue);
      // A settled, tainted screen may carry a preview of the explicit grid.
      // Keep the unresolved issue and never treat other refinements as paint.
      if (
        layoutReadUnknown &&
        declaration.property === "gridTemplateColumns" &&
        node.props?.["data-dui-layout-read"]?.value === "unknown" &&
        resolved.unresolved.refinement?.kind === "tracks"
      ) {
        values.gridTemplateColumns = resolved.unresolved.refinement;
      }
      if (!resolved.value && INHERITED_PROPERTIES.has(declaration.property))
        delete values[declaration.property];
    }
    if (resolved.value) values[declaration.property] = resolved.value;
    if (
      declaration.property === "position" ||
      POSITION_INSET_PROPERTIES.has(String(declaration.property))
    ) {
      const exactDespiteIssue =
        resolved.value?.kind === "cssText" &&
        resolved.unresolved?.reason === LOCAL_EVALUATION_UNKNOWN_REASON;
      if (resolved.value && (!issue || exactDespiteIssue)) {
        positioningUnknown.delete(String(declaration.property));
      } else if (issue) {
        positioningUnknown.set(String(declaration.property), issue);
      }
    }
  }
  for (const entry of node.unresolvedStyle ?? []) {
    unresolved.push({
      text: String(entry.text ?? "unmapped style"),
      reason: String(entry.reason ?? "unresolved style"),
    });
  }
  return { values, unresolved, positioningUnknown };
}

function cssFontFamilyNames(raw: string): string[] {
  const parts: string[] = [];
  let current = "";
  let quote: string | undefined;
  let escaped = false;
  const push = () => {
    let part = current.trim();
    if (
      part.length >= 2 &&
      ((part.startsWith('"') && part.endsWith('"')) || (part.startsWith("'") && part.endsWith("'")))
    )
      part = part.slice(1, -1);
    part = part.replace(/\\(["'\\])/g, "$1").trim();
    if (part) parts.push(part.toLowerCase());
    current = "";
  };
  for (const character of raw) {
    if (escaped) {
      current += character;
      escaped = false;
      continue;
    }
    if (character === "\\") {
      current += character;
      escaped = true;
      continue;
    }
    if (quote) {
      current += character;
      if (character === quote) quote = undefined;
      continue;
    }
    if (character === '"' || character === "'") {
      quote = character;
      current += character;
    } else if (character === ",") push();
    else current += character;
  }
  push();
  return parts;
}

function unprovenScreenFontFamilies(model: Json): Set<string> {
  const families = new Set<string>();
  for (const face of model.documentStyle?.fontFaces ?? []) {
    if (typeof face.family !== "string" || !face.family) continue;
    if (
      face.screenEvidence?.status === "applies" ||
      face.screenEvidence?.status === "does-not-apply"
    )
      continue;
    families.add(face.family.toLowerCase());
  }
  return families;
}

function addUnprovenFontFamilyEvidence(
  values: StyleValues,
  unresolved: UnresolvedIssue[],
  unprovenFamilies: Set<string>,
): void {
  if (!unprovenFamilies.size || values.fontFamily?.kind !== "keyword") return;
  const used = cssFontFamilyNames(String(values.fontFamily.value)).filter((family) =>
    unprovenFamilies.has(family),
  );
  if (!used.length) return;
  const reason = `font face screen applicability is unknown for ${used.join(", ")}`;
  if (!unresolved.some((issue) => issue.property === "fontFamily" && issue.reason === reason))
    unresolved.push({
      property: "fontFamily",
      text: String(values.fontFamily.value),
      reason,
      fontEvidence: "unknown",
    });
}

function unresolvedDataset(unresolved: UnresolvedIssue[]): string {
  return [...new Set(unresolved.map((issue) => issue.property ?? "unmappedStyle"))].join(" ");
}

function setFontEvidenceDataset(element: HTMLElement, unresolved: UnresolvedIssue[]): void {
  if (unresolved.some((issue) => issue.fontEvidence === "unknown")) {
    element.dataset.duiFontEvidence = "unknown";
  } else {
    delete element.dataset.duiFontEvidence;
  }
}

function transformPercentAxes(value: Json | undefined): {
  x: boolean;
  y: boolean;
} {
  const axes = { x: false, y: false };
  if (value?.kind !== "transforms") return axes;
  for (const operation of value.operations ?? []) {
    const translate = operation.translate;
    if (!translate) continue;
    axes.x ||= translate.x?.unit === "percent";
    axes.y ||= translate.y?.unit === "percent";
  }
  return axes;
}

const HORIZONTAL_SIZE_UNCERTAINTIES = new Set([
  "width",
  "minWidth",
  "maxWidth",
  "left",
  "right",
  "insetInlineStart",
  "insetInlineEnd",
  "marginStart",
  "marginEnd",
  "marginLeft",
  "marginRight",
  "paddingStart",
  "paddingEnd",
  "paddingLeft",
  "paddingRight",
  "borderLeftWidth",
  "borderRightWidth",
  "flexBasis",
  "boxSizing",
]);
const VERTICAL_SIZE_UNCERTAINTIES = new Set([
  "height",
  "minHeight",
  "maxHeight",
  "top",
  "bottom",
  "insetBlockStart",
  "insetBlockEnd",
  "marginTop",
  "marginBottom",
  "paddingTop",
  "paddingBottom",
  "borderTopWidth",
  "borderBottomWidth",
  "flexBasis",
  "boxSizing",
]);

// A percentage translate is paint evidence only after the element's used size is known.
// When a sizing input stayed unresolved, applying the transform would turn that uncertainty
// into a confident off-layout paint shift. Keep the box in flow and report the transform as
// unresolved instead of guessing either the size or the translation.
function containUncertainPercentTransform(
  values: StyleValues,
  unresolved: UnresolvedIssue[],
): void {
  const axes = transformPercentAxes(values.transform);
  if (!axes.x && !axes.y) return;
  const uncertain = new Set(unresolved.map((issue) => issue.property));
  const horizontal =
    axes.x && [...HORIZONTAL_SIZE_UNCERTAINTIES].some((property) => uncertain.has(property));
  const vertical =
    axes.y && [...VERTICAL_SIZE_UNCERTAINTIES].some((property) => uncertain.has(property));
  if (!horizontal && !vertical) return;
  delete values.transform;
  unresolved.push({
    property: "transform",
    text: "percentage transform",
    reason: "percentage transform depends on an unresolved element size",
  });
}

const POSITION_INSET_PROPERTIES = new Set(["top", "right", "bottom", "left"]);
const POSITIONED_SCHEMES = new Set(["relative", "absolute", "fixed", "sticky"]);
const POSITIONING_UNRESOLVED_PROPERTY = "positioning";
const POSITIONING_CSS_PROPERTIES = [
  "position",
  "top",
  "right",
  "bottom",
  "left",
  "inset",
  "inset-inline",
  "inset-inline-start",
  "inset-inline-end",
  "inset-block",
  "inset-block-start",
  "inset-block-end",
];

function positioningUncertainty(
  values: StyleValues,
  unknownInputs: Map<string, UnresolvedIssue>,
  inlineOverrides: {
    values: Map<string, string>;
    unknown: Map<string, UnresolvedIssue>;
  },
):
  | {
      inputs: string[];
      reason: string;
      approximation: "normal-flow" | "proven-scheme";
    }
  | undefined {
  const effectiveUnknown = new Map(unknownInputs);
  for (const property of inlineOverrides.values.keys()) effectiveUnknown.delete(property);
  for (const [property, issue] of inlineOverrides.unknown) effectiveUnknown.set(property, issue);
  const positionIssue = effectiveUnknown.get("position");
  const insetIssues = [...POSITION_INSET_PROPERTIES]
    .map((property) => effectiveUnknown.get(property))
    .filter((issue): issue is UnresolvedIssue => issue !== undefined);
  if (positionIssue) {
    const inputs = [
      "position",
      ...insetIssues.map((issue) => String(issue.property)).filter((property) => property),
    ];
    const insetDetail = insetIssues.length
      ? `; inset input${insetIssues.length === 1 ? "" : "s"} ${insetIssues
          .map((issue) => `${issue.property} (${issue.reason})`)
          .join(", ")} also unresolved`
      : "";
    return {
      inputs: [...new Set(inputs)],
      reason: `box position is unknown because position is unresolved (${positionIssue.reason})${insetDetail}; normal-flow layout is only an unverified approximation`,
      approximation: "normal-flow",
    };
  }
  if (!insetIssues.length) return undefined;
  // CSS Positioned Layout §3.1: the inset properties apply only to positioned elements.
  // For a proven static box an unresolved inset therefore changes nothing. For every other
  // scheme the insets participate in the positioning constraint system, so an unresolved one
  // makes the used position unknown even when the positioning scheme itself is proven.
  const scheme =
    inlineOverrides.values.get("position")?.trim().toLowerCase() ?? keywordCss(values.position);
  if (!scheme || scheme === "static") return undefined;
  const inputs = [...new Set(insetIssues.map((issue) => String(issue.property)))];
  const detail = insetIssues.map((issue) => `${issue.property} (${issue.reason})`).join(", ");
  if (!POSITIONED_SCHEMES.has(scheme)) {
    return {
      inputs,
      reason: `box position is unknown because position ${scheme} is not a proven positioning scheme and inset input${insetIssues.length === 1 ? "" : "s"} ${detail} are unresolved; normal-flow layout is only an unverified approximation`,
      approximation: "normal-flow",
    };
  }
  return {
    inputs,
    reason: `box position is unknown because position ${scheme} depends on unresolved inset input${insetIssues.length === 1 ? "" : "s"} ${detail}; the proven scheme is preserved and unresolved inset inputs are left unset; the painted position is only an unverified approximation`,
    approximation: "proven-scheme",
  };
}

// CSS Positioned Layout gives no fallback positioning scheme for an unknown position: static
// is merely the property's initial value, and auto is merely an inset's initial value. Never
// apply either as though it were proven. When the scheme itself is unknown, keep the box in
// normal flow only as a labelled, geometry-excluded approximation. When the scheme is proven
// but an inset is unknown, preserve that proven layout participation and remove only the
// unknown inset inputs; the resulting painted position is still only a labelled approximation.
function neutralizeUncertainPosition(
  values: StyleValues,
  unresolved: UnresolvedIssue[],
  unknownInputs: Map<string, UnresolvedIssue>,
  inlineOverrides: {
    values: Map<string, string>;
    unknown: Map<string, UnresolvedIssue>;
  },
): void {
  const uncertainty = positioningUncertainty(values, unknownInputs, inlineOverrides);
  if (!uncertainty) return;
  if (uncertainty.approximation === "normal-flow") {
    delete values.position;
    for (const property of POSITION_INSET_PROPERTIES) delete values[property];
  } else {
    for (const property of uncertainty.inputs) delete values[property];
  }
  if (!unresolved.some((issue) => issue.property === POSITIONING_UNRESOLVED_PROPERTY)) {
    unresolved.push({
      property: POSITIONING_UNRESOLVED_PROPERTY,
      text: uncertainty.inputs.join(" "),
      reason: uncertainty.reason,
      positioningProperties: uncertainty.inputs,
      positioningApproximation: uncertainty.approximation,
    });
  }
}

function uncertainPositioningIssue(unresolved: UnresolvedIssue[]): UnresolvedIssue | undefined {
  return unresolved.find((issue) => issue.property === POSITIONING_UNRESOLVED_PROPERTY);
}

function clearUncertainPositionStyles(element: HTMLElement, unresolved: UnresolvedIssue[]): void {
  const issue = uncertainPositioningIssue(unresolved);
  if (!issue) return;
  if (issue.positioningApproximation !== "proven-scheme") {
    for (const property of POSITIONING_CSS_PROPERTIES) element.style.removeProperty(property);
    return;
  }
  // Keep the proven scheme and proven physical insets. Remove the unknown physical inputs,
  // plus shorthand/logical inset spellings because one of those spellings may have been the
  // source of the unresolved physical input in an inline style object.
  for (const property of issue.positioningProperties ?? []) element.style.removeProperty(property);
  for (const property of POSITIONING_CSS_PROPERTIES) {
    if (property !== "position" && !POSITION_INSET_PROPERTIES.has(property))
      element.style.removeProperty(property);
  }
}

function setPositioningDataset(element: HTMLElement, unresolved: UnresolvedIssue[]): void {
  const issue = uncertainPositioningIssue(unresolved);
  if (!issue) {
    delete element.dataset.duiPositioning;
    delete element.dataset.duiPositioningReason;
    delete element.dataset.duiPositioningApproximation;
    delete element.dataset.duiPositioningProperties;
    return;
  }
  element.dataset.duiPositioning = "unverified";
  element.dataset.duiPositioningReason = issue.reason;
  element.dataset.duiPositioningApproximation = issue.positioningApproximation ?? "normal-flow";
  element.dataset.duiPositioningProperties = (issue.positioningProperties ?? []).join(" ");
}

function updateUnresolvedLabel(
  label: HTMLElement,
  unresolved: UnresolvedIssue[],
  enabled: boolean,
): void {
  if (!enabled || !unresolved.length) {
    label.hidden = true;
    label.textContent = "";
    label.removeAttribute("title");
    label.removeAttribute("data-dui-unresolved");
    return;
  }
  label.hidden = false;
  const positioningIssue = uncertainPositioningIssue(unresolved);
  label.textContent = positioningIssue
    ? `!position unknown (${positioningIssue.positioningApproximation ?? "normal-flow"} approximation)`
    : `!${unresolved.length}`;
  label.dataset.duiUnresolved = unresolvedDataset(unresolved);
  label.title = unresolved
    .map((issue) => `${issue.property ?? "unmapped style"}: ${issue.text} - ${issue.reason}`)
    .join("\n");
}

function clearPlaceholderBadgeReserves(root: ParentNode): void {
  for (const placeholder of root.querySelectorAll<HTMLElement>(".dui-placeholder")) {
    placeholder.style.setProperty("--dui-placeholder-badge-start", "0px");
    placeholder.style.setProperty("--dui-placeholder-badge-end", "0px");
  }
}

function overlaps(left: DOMRect, right: DOMRect): boolean {
  return (
    left.left < right.right &&
    left.right > right.left &&
    left.top < right.bottom &&
    left.bottom > right.top
  );
}

function reservePlaceholderTextFromBadges(rendered: RenderedElement[], root: ParentNode): void {
  clearPlaceholderBadgeReserves(root);
  const placeholders = [...root.querySelectorAll<HTMLElement>(".dui-placeholder")];
  if (!placeholders.length) return;
  for (const entry of rendered) {
    if (entry.label.hidden) continue;
    const badge = entry.label.getBoundingClientRect();
    if (!badge.width || !badge.height) continue;
    for (const placeholder of placeholders) {
      const rect = placeholder.getBoundingClientRect();
      if (!overlaps(badge, rect)) continue;
      const side = badge.left + badge.width / 2 < rect.left + rect.width / 2 ? "start" : "end";
      const property = `--dui-placeholder-badge-${side}`;
      const current = Number.parseFloat(placeholder.style.getPropertyValue(property)) || 0;
      placeholder.style.setProperty(property, `${Math.max(current, Math.ceil(badge.width) + 4)}px`);
    }
  }
}

function markRegionPlaceholders(root: ParentNode): void {
  for (const placeholder of root.querySelectorAll<HTMLElement>(".dui-placeholder")) {
    const rect = placeholder.getBoundingClientRect();
    const parent = placeholder.parentElement?.getBoundingClientRect();
    const fillsWidth = parent !== undefined && parent.width > 0 && rect.width >= parent.width - 2;
    const region = rect.width >= 120 && rect.height >= 24 && (fillsWidth || rect.height >= 48);
    placeholder.classList.toggle("dui-placeholder-region", region);
  }
}

function positionUnresolvedLabels(
  rendered: RenderedElement[],
  layer: HTMLElement,
  root: ParentNode,
): void {
  const layerRect = layer.getBoundingClientRect();
  const viewportLeft = window.scrollX;
  const viewportTop = window.scrollY;
  const viewportRight = viewportLeft + window.innerWidth;
  const viewportBottom = viewportTop + window.innerHeight;
  const gap = 2;
  for (const entry of rendered) {
    const label = entry.label;
    if (label.hidden) continue;
    const computedStyle = getComputedStyle(entry.element);
    if (
      computedStyle.display === "none" ||
      computedStyle.visibility === "hidden" ||
      computedStyle.visibility === "collapse"
    ) {
      label.hidden = true;
      continue;
    }
    const target = entry.element.getBoundingClientRect();
    const targetDocument = {
      left: target.left + window.scrollX,
      right: target.right + window.scrollX,
      top: target.top + window.scrollY,
      bottom: target.bottom + window.scrollY,
    };
    const badge = label.getBoundingClientRect();
    const width = badge.width || 12;
    const height = badge.height || 12;
    const candidates = [
      { x: targetDocument.right + gap, y: targetDocument.top },
      { x: targetDocument.left, y: targetDocument.top - height - gap },
      { x: targetDocument.left, y: targetDocument.bottom + gap },
      { x: targetDocument.right - width - gap, y: targetDocument.top + gap },
    ];
    let position = candidates.find(
      (candidate) =>
        candidate.x >= viewportLeft &&
        candidate.y >= viewportTop &&
        candidate.x + width <= viewportRight &&
        candidate.y + height <= viewportBottom,
    );
    if (!position) {
      const fallback = candidates[candidates.length - 1];
      position = {
        x: Math.min(
          Math.max(fallback.x, viewportLeft),
          Math.max(viewportLeft, viewportRight - width),
        ),
        y: Math.min(
          Math.max(fallback.y, viewportTop),
          Math.max(viewportTop, viewportBottom - height),
        ),
      };
    }
    label.style.left = `${position.x - (layerRect.left + window.scrollX)}px`;
    label.style.top = `${position.y - (layerRect.top + window.scrollY)}px`;
  }
  reservePlaceholderTextFromBadges(rendered, root);
}

function sizeCss(value: Json | undefined, input: Required<RenderInput>): string | undefined {
  const keyword = keywordCss(value);
  if (keyword === "auto") return "auto";
  if (keyword === "fill") return "100%";
  if (keyword === "fit") return "fit-content";
  if (keyword === "none") return "none";
  return scalarCss(value, input);
}

function flexBasisCss(value: Json | undefined, input: Required<RenderInput>): string | undefined {
  const keyword = keywordCss(value);
  if (keyword) return keyword;
  return scalarCss(value, input);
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

function trackCss(track: Json | string, input: Required<RenderInput>): string {
  if (typeof track === "string") return track;
  if (track.fr !== undefined) return `${track.fr}fr`;
  if (track.min !== undefined)
    return `minmax(${trackCss(track.min, input)}, ${trackCss(track.max, input)})`;
  return lengthCss(track, input);
}

function fillAxisCss(axis: Json | undefined, input: Required<RenderInput>): string {
  const alignment = Number(axis?.alignment ?? 0) * 100;
  const offset = axis?.offset ? lengthCss(axis.offset, input) : undefined;
  if (!offset) return `${alignment}%`;
  if (alignment === 0) return offset;
  if (alignment === 100 && offset.startsWith("-")) return `calc(100% - ${offset.slice(1)})`;
  return `calc(${alignment}% + ${offset})`;
}

function fillPositionCss(position: Json | undefined, input: Required<RenderInput>): string {
  return `${fillAxisCss(position?.x, input)} ${fillAxisCss(position?.y, input)}`;
}

function fillPaintCss(paint: Json, input: Required<RenderInput>): string | undefined {
  switch (paint.kind) {
    case "solid":
      return `linear-gradient(${paint.color}, ${paint.color})`;
    case "linearGradient":
    case "radialGradient":
    case "conicGradient":
      return gradientCss(
        paint,
        (value) => lengthCss(value, input),
        (value) => fillPositionCss(value, input),
      );
    case "image": {
      const reference = paint.reference;
      if (reference?.kind === "external") return `url(${JSON.stringify(reference.url)})`;
      if (reference?.kind === "asset" && input.assetBaseUrl)
        return `url(${JSON.stringify(new URL(reference.asset, input.assetBaseUrl).href)})`;
      // Project references are intentionally not fetched from source paths here.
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

function fillSizeCss(size: Json | undefined, input: Required<RenderInput>): string {
  if (!size) return "auto";
  switch (size.kind) {
    case "cover":
    case "contain":
      return size.kind;
    case "explicit": {
      const width = size.width ? lengthCss(size.width, input) : "auto";
      const height = size.height ? lengthCss(size.height, input) : "auto";
      return `${width} ${height}`;
    }
    default:
      return "auto";
  }
}

function fillBoxCss(box: Json | string | undefined, fallback: string): string {
  return String(box ?? fallback).replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);
}

type LayerListCss = Record<
  | "images"
  | "sizes"
  | "positions"
  | "repeats"
  | "origins"
  | "clips"
  | "blends"
  | "modes"
  | "composites",
  string[]
>;

/** One CSS list per part of the layers, all of the same length. */
function layerListCss(value: Json, input: Required<RenderInput>): LayerListCss {
  const list: LayerListCss = {
    images: [],
    sizes: [],
    positions: [],
    repeats: [],
    origins: [],
    clips: [],
    blends: [],
    modes: [],
    composites: [],
  };
  // CSS uses front-most first; the neutral value is painter order (back to front).
  for (const layer of [...(value.layers ?? [])].reverse()) {
    const image = fillPaintCss(layer.paint, input);
    if (!image) continue;
    list.images.push(image);
    list.sizes.push(fillSizeCss(layer.size, input));
    list.positions.push(fillPositionCss(layer.position, input));
    list.repeats.push(fillRepeatCss(layer.repeat));
    list.origins.push(
      fillBoxCss(layer.origin, value.kind === "fillLayers" ? "padding-box" : "border-box"),
    );
    list.clips.push(fillBoxCss(layer.clip, "border-box"));
    list.blends.push(fillBoxCss(layer.blendMode, "normal"));
    list.modes.push(fillBoxCss(layer.mode, "match-source"));
    list.composites.push(layer.composite ?? "add");
  }
  return list;
}

function applyFillLayers(style: CSSStyleDeclaration, value: Json, input: Required<RenderInput>) {
  if (value?.kind !== "fillLayers") return;
  const list = layerListCss(value, input);
  style.backgroundImage = list.images.length ? list.images.join(", ") : "none";
  style.backgroundSize = list.sizes.join(", ") || "auto";
  style.backgroundPosition = list.positions.join(", ") || "0% 0%";
  style.backgroundRepeat = list.repeats.join(", ") || "repeat";
  style.backgroundOrigin = list.origins.join(", ") || "padding-box";
  style.backgroundClip = list.clips.join(", ") || "border-box";
  style.backgroundBlendMode = list.blends.join(", ") || "normal";
}

/** Whether a model node has an absolutely positioned descendant. */
function hasAbsoluteDescendant(node: Json): boolean {
  return (node.children ?? []).some(
    (child: Json) =>
      (child.style ?? []).some(
        (declaration: Json) =>
          declaration.property === "position" && declaration.value?.value === "absolute",
      ) || hasAbsoluteDescendant(child),
  );
}

/**
 * Fill layers over the content of a box (`foregroundLayers`). The web has no such property;
 * the reference draws them on an absolutely positioned last child that covers the border box
 * and repeats the box's border widths, padding and corners, so each layer has the same origin
 * and clip boxes as on the box itself. A static box becomes `position: relative` for it,
 * unless that would move an absolutely positioned descendant, which is reported instead.
 */
function foregroundOverlay(
  element: HTMLElement,
  node: Json,
  values: StyleValues,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): HTMLElement | undefined {
  const layers = values.foregroundLayers;
  if (layers?.kind !== "fillLayers") return undefined;
  const style = element.style;
  if (!style.position || style.position === "static") {
    if (hasAbsoluteDescendant(node)) {
      unresolved.push({
        property: "foregroundLayers",
        text: "foreground layers",
        reason:
          "the reference overlay needs the box as containing block, which would move its absolutely positioned descendants",
      });
      return undefined;
    }
    style.position = "relative";
  }
  const overlay = document.createElement("div");
  overlay.dataset.duiForeground = "";
  const sides = ["Top", "Right", "Bottom", "Left"] as const;
  for (const side of sides) {
    const lineStyle = style.getPropertyValue(`border-${side.toLowerCase()}-style`);
    const width =
      !lineStyle || lineStyle === "none" || lineStyle === "hidden"
        ? "0px"
        : style.getPropertyValue(`border-${side.toLowerCase()}-width`) || "medium";
    overlay.style.setProperty(side.toLowerCase(), `calc(-1 * ${width})`);
    // Not `inherit`: a computed border width keeps its length under `border-style: none`.
    overlay.style.setProperty(`border-${side.toLowerCase()}-width`, width);
  }
  // `inherit` takes the box's computed edges, whichever properties set them.
  overlay.style.padding = "inherit";
  overlay.style.position = "absolute";
  overlay.style.borderStyle = "solid";
  overlay.style.borderColor = "transparent";
  overlay.style.borderRadius = "inherit";
  overlay.style.pointerEvents = "none";
  applyFillLayers(overlay.style, layers, input);
  return overlay;
}

function applyMaskLayers(
  style: CSSStyleDeclaration,
  value: Json | undefined,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): void {
  if (value?.kind !== "fillLayers") return;
  const list = layerListCss({ ...value, kind: "maskLayers" }, input);
  // A layer that cannot be loaded would hide the element or show it whole.
  if (list.images.length < (value.layers ?? []).length) {
    unresolved.push({
      property: "maskLayers",
      text: "mask image",
      reason: "a mask image is not available to this renderer",
    });
    return;
  }
  style.maskImage = list.images.join(", ") || "none";
  style.maskSize = list.sizes.join(", ") || "auto";
  style.maskPosition = list.positions.join(", ") || "0% 0%";
  style.maskRepeat = list.repeats.join(", ") || "repeat";
  style.maskOrigin = list.origins.join(", ") || "border-box";
  style.maskClip = list.clips.join(", ") || "border-box";
  style.setProperty("mask-mode", list.modes.join(", ") || "match-source");
  style.maskComposite = list.composites.join(", ") || "add";
}

/** Filter functions of the model that CSS has none for. */
const FILTERS_BEYOND_CSS: Record<string, string> = {
  colorMatrix: "a color matrix",
  alphaThreshold: "an alpha threshold",
  edgeStretch: "a stretch of a box from its edge",
  edgeExtend: "the edge of a box repeated past it",
};

/** Filter functions in the order they apply (Filter Effects 1 §6); reports those CSS lacks. */
function filterCss(
  value: Json | undefined,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): string | undefined {
  if (value?.kind !== "filters") return undefined;
  const beyond = value.operations?.find(({ kind }: Json) => FILTERS_BEYOND_CSS[kind as string]);
  if (beyond) {
    unresolved.push({
      property: "filter",
      text: `filter: ${beyond.kind}`,
      reason: `CSS has no filter function for ${FILTERS_BEYOND_CSS[beyond.kind as string]}`,
    });
    return undefined;
  }
  const operations = (value.operations ?? []).map((operation: Json) => {
    switch (operation.kind) {
      case "blur":
        return `blur(${lengthCss(operation.radius, input)})`;
      case "hueRotate":
        return `hue-rotate(${operation.degrees}deg)`;
      case "dropShadow":
        return `drop-shadow(${[operation.x, operation.y, operation.blur]
          .map((length: Json) => lengthCss(length, input))
          .join(" ")}${operation.color ? ` ${operation.color}` : ""})`;
      default:
        return `${operation.kind}(${operation.amount})`;
    }
  });
  return operations.join(" ") || "none";
}

/** The parts of a nine-slice image as CSS writes them; `undefined` without a source. */
function nineSliceParts(
  value: Json,
  input: Required<RenderInput>,
): { source: string; slice: string; width: string; outset: string; repeat: string } | undefined {
  const source = fillPaintCss(value.source, input);
  if (!source) return undefined;
  const edges = (amounts: Json) =>
    ["top", "right", "bottom", "left"]
      .map((side) =>
        typeof amounts[side] === "object" ? lengthCss(amounts[side], input) : amounts[side],
      )
      .join(" ");
  return {
    source,
    slice: `${edges(value.slice)}${value.fill ? " fill" : ""}`,
    width: edges(value.width),
    outset: edges(value.outset),
    repeat: `${value.repeat.x} ${value.repeat.y}`,
  };
}

/** A nine-slice image is CSS `border-image` (CSS Backgrounds 3 §6). */
function applyBorderImage(
  style: CSSStyleDeclaration,
  value: Json | undefined,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): void {
  if (value?.kind === "keyword") style.borderImage = String(value.value);
  if (value?.kind !== "nineSlice") return;
  const parts = nineSliceParts(value, input);
  if (!parts) {
    unresolved.push({
      property: "borderImage",
      text: "border image",
      reason: "the border image is not available to this renderer",
    });
    return;
  }
  style.borderImageSource = parts.source;
  style.borderImageSlice = parts.slice;
  style.borderImageWidth = parts.width;
  style.borderImageOutset = parts.outset;
  style.borderImageRepeat = parts.repeat;
}

/** A nine-slice mask is `-webkit-mask-box-image`, the mask border syntax Chromium parses. */
function applyMaskBorder(
  style: CSSStyleDeclaration,
  value: Json | undefined,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): void {
  if (value?.kind !== "nineSlice") return;
  const parts = nineSliceParts(value, input);
  if (!parts) {
    unresolved.push({
      property: "maskBorder",
      text: "mask border",
      reason: "the mask border image is not available to this renderer",
    });
    return;
  }
  style.setProperty("-webkit-mask-box-image-source", parts.source);
  style.setProperty("-webkit-mask-box-image-slice", parts.slice);
  style.setProperty("-webkit-mask-box-image-width", parts.width);
  style.setProperty("-webkit-mask-box-image-outset", parts.outset);
  style.setProperty("-webkit-mask-box-image-repeat", parts.repeat);
}

/** A reflection is `-webkit-box-reflect`, with its mask in the mask box image syntax. */
function applyReflection(
  style: CSSStyleDeclaration,
  value: Json | undefined,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): void {
  if (value?.kind !== "reflection") return;
  let css = `${value.direction} ${lengthCss(value.offset, input)}`;
  if (value.mask?.kind === "nineSlice") {
    const parts = nineSliceParts(value.mask, input);
    if (!parts) {
      unresolved.push({
        property: "reflection",
        text: "reflection mask",
        reason: "the reflection mask image is not available to this renderer",
      });
      return;
    }
    css += ` ${parts.source} ${parts.slice} / ${parts.width} / ${parts.outset} ${parts.repeat}`;
  }
  style.setProperty("-webkit-box-reflect", css);
}

/**
 * A content image cut into nine parts (`imageSlice`). The web has no such property; the
 * reference draws the image as the img's own border image with `fill`, `auto` widths and no
 * outset, and moves the content image out of the content box. A border image covers the
 * border box, so an img with padding or a border, or with an `imageResolution` (Chrome
 * reads slice numbers of an `image-set()` in its natural size), is reported instead.
 */
function applyImageSlice(
  element: HTMLElement,
  values: StyleValues,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): void {
  const value = values.imageSlice;
  if (value?.kind !== "imageSlice" || !(element instanceof HTMLImageElement)) return;
  const url = element.getAttribute("src") ?? element.srcset.split(" ")[0];
  const boxEdge = Object.entries(values).some(
    ([property, edge]) =>
      /^(padding|border(Top|Right|Bottom|Left)?Width)/.test(property) &&
      edge?.kind === "length" &&
      edge.value !== 0,
  );
  const resolution = values.imageResolution;
  const scaled = resolution?.kind === "number" && resolution.value !== 1;
  if (!url || boxEdge || scaled) {
    unresolved.push({
      property: "imageSlice",
      text: "image slice",
      reason: !url
        ? "the image is not available to this renderer"
        : "the reference draws an image slice as a border image over the border box at the image's own resolution",
    });
    return;
  }
  const slice = ["top", "right", "bottom", "left"]
    .map((side) =>
      typeof value.slice[side] === "object"
        ? lengthCss(value.slice[side], input)
        : value.slice[side],
    )
    .join(" ");
  element.style.borderImage = `url("${url}") ${slice} fill / auto / 0 ${value.repeat.x} ${value.repeat.y}`;
  element.style.objectFit = "none";
  element.style.objectPosition = "100000px 0";
}

/** The place on a path (CSS Motion Path 1). */
function applyOffsetPath(
  style: CSSStyleDeclaration,
  values: StyleValues,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): void {
  const path = values.offsetPath;
  if (path?.kind === "keyword") style.offsetPath = String(path.value);
  if (path?.kind === "clipShape") {
    const clip = path.clips?.[0] ?? {};
    const shape = clipShapeCss(clip.shape ?? {}, input);
    const box = clip.referenceBox ? ` ${clipBoxCss(String(clip.referenceBox))}` : "";
    if (shape) style.offsetPath = `${shape}${box}`;
    else
      unresolved.push({
        property: "offsetPath",
        text: "offset path",
        reason: "the shape cannot be written as a CSS offset-path value",
      });
  }
  const distance = scalarCss(values.offsetDistance, input);
  if (distance) style.offsetDistance = distance;
  if (values.offsetRotateMode || values.offsetRotateAngle) {
    const mode = keywordCss(values.offsetRotateMode) ?? "auto";
    style.offsetRotate = `${mode === "fixed" ? "" : mode} ${values.offsetRotateAngle?.value ?? 0}deg`;
  }
  applyOffsetPoints(style, values, input, unresolved);
}

/**
 * `offset-anchor` and `offset-position` from their axes. CSS has their keywords only for both
 * axes at once: an axis left unset takes its initial keyword, an `auto` anchor axis is the
 * transform origin's axis, a `normal` position axis is the centre (Motion Path 1 §2.1, §2.4),
 * and a position with one `auto` axis has no CSS value.
 */
function applyOffsetPoints(
  style: CSSStyleDeclaration,
  values: StyleValues,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): void {
  const origin = (axis: Json | undefined) => (axis ? scalarCss(axis, input) : "50%");
  const points = [
    ["offset-anchor", "offsetAnchor", "auto", [values.transformOriginX, values.transformOriginY]],
    ["offset-position", "offsetPosition", "normal", [undefined, undefined]],
  ] as const;
  for (const [css, property, initial, origins] of points) {
    const set = [values[`${property}X`], values[`${property}Y`]];
    if (!set[0] && !set[1]) continue;
    const axes = set.map((axis) => keywordCss(axis) ?? (axis ? undefined : initial));
    if (axes[0] !== undefined && axes[0] === axes[1]) {
      style.setProperty(css, axes[0]);
      continue;
    }
    if (axes.includes("auto") && property === "offsetPosition") {
      unresolved.push({
        property: set[0] && axes[0] === "auto" ? "offsetPositionX" : "offsetPositionY",
        text: "offset position",
        reason: "CSS offset-position has auto only for both axes",
      });
      continue;
    }
    const parts = set.map((axis, index) => {
      const keyword = axes[index];
      if (keyword === "auto") return origin(origins[index]);
      if (keyword === "normal") return "50%";
      return scalarCss(axis, input);
    });
    if (parts.every(Boolean)) style.setProperty(css, parts.join(" "));
  }
}

/** The segments of a path as SVG path data. */
function pathDataCss(segments: Json[]): string {
  return segments
    .map((segment) => {
      const { kind, x1, y1, x2, y2, x, y } = segment;
      switch (kind) {
        case "move":
          return `M${x} ${y}`;
        case "line":
          return `L${x} ${y}`;
        case "cubic":
          return `C${x1} ${y1} ${x2} ${y2} ${x} ${y}`;
        case "quadratic":
          return `Q${x1} ${y1} ${x} ${y}`;
        case "arc": {
          // `largeArc` is the schema name; models written before 2026-12-23 say `large_arc`.
          const flags = [segment.largeArc ?? segment.large_arc, segment.sweep].map(Number);
          return `A${segment.rx} ${segment.ry} ${segment.rotation} ${flags.join(" ")} ${x} ${y}`;
        }
        default:
          return "Z";
      }
    })
    .join(" ");
}

function transformCss(value: Json | undefined, input: Required<RenderInput>): string | undefined {
  if (!value || value.kind !== "transforms") return undefined;
  const operations = [...(value.operations ?? [])].reverse().map((operation: Json) => {
    const { translate, scale, rotate, skew, matrix, rotate3d, perspective, matrix3d } = operation;
    if (translate) {
      const axes = [translate.x, translate.y].map((axis) => lengthCss(axis, input)).join(", ");
      return translate.z
        ? `translate3d(${axes}, ${lengthCss(translate.z, input)})`
        : `translate(${axes})`;
    }
    if (scale)
      return scale.z === undefined
        ? `scale(${scale.x}, ${scale.y})`
        : `scale3d(${scale.x}, ${scale.y}, ${scale.z})`;
    if (rotate) return `rotate(${rotate.degrees}deg)`;
    if (skew) return `skew(${skew.x}deg, ${skew.y}deg)`;
    if (matrix)
      return `matrix(${[matrix.a, matrix.b, matrix.c, matrix.d, matrix.e, matrix.f].join(", ")})`;
    if (rotate3d)
      return `rotate3d(${rotate3d.x}, ${rotate3d.y}, ${rotate3d.z}, ${rotate3d.degrees}deg)`;
    if (perspective)
      return `perspective(${perspective.distance ? lengthCss(perspective.distance, input) : "none"})`;
    if (matrix3d) return `matrix3d(${matrix3d.join(", ")})`;
    return "";
  });
  return operations.filter(Boolean).join(" ") || undefined;
}

function clipBoxCss(box: string): string {
  return box.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);
}

function clipLengthCss(length: Json, input: Required<RenderInput>): string {
  return lengthCss(length, input);
}

function clipCornersCss(corners: Json, input: Required<RenderInput>): string {
  const names = ["topLeft", "topRight", "bottomRight", "bottomLeft"] as const;
  const horizontal = names.map((name) => clipLengthCss(corners[name]?.x ?? {}, input));
  const vertical = names.map((name) => clipLengthCss(corners[name]?.y ?? {}, input));
  return horizontal.join(" ") === vertical.join(" ")
    ? horizontal.join(" ")
    : `${horizontal.join(" ")} / ${vertical.join(" ")}`;
}

function clipRoundCss(round: Json | undefined, input: Required<RenderInput>): string {
  return round ? ` round ${clipCornersCss(round, input)}` : "";
}

function clipRadiusCss(radius: unknown, input: Required<RenderInput>): string | undefined {
  if (typeof radius === "string") return radius.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);
  if (radius && typeof radius === "object" && ("unit" in radius || "sum" in radius))
    return clipLengthCss(radius as Json, input);
  return undefined;
}

function clipCenterCss(center: Json, input: Required<RenderInput>): string {
  return `at ${fillAxisCss(center.x, input)} ${fillAxisCss(center.y, input)}`;
}

// Serialize one neutral clip shape back to the CSS basic-shape grammar it means
// (CSS Masking 1 §5.1). Percentages stay symbolic: the browser resolves them against
// the same reference box the model names, so no layout read is needed here.
function clipShapeCss(shape: Json, input: Required<RenderInput>): string | undefined {
  if (shape.inset) {
    const inset = shape.inset;
    const edges = [inset.top, inset.right, inset.bottom, inset.left]
      .map((edge: Json) => clipLengthCss(edge, input))
      .join(" ");
    return `inset(${edges}${clipRoundCss(inset.round, input)})`;
  }
  if (shape.xywh) {
    const rect = shape.xywh;
    const parts = [rect.x, rect.y, rect.width, rect.height]
      .map((edge: Json) => clipLengthCss(edge, input))
      .join(" ");
    return `xywh(${parts}${clipRoundCss(rect.round, input)})`;
  }
  if (shape.rect) {
    const rect = shape.rect;
    const edge = (value: Json | string) =>
      typeof value === "string" ? value : clipLengthCss(value as Json, input);
    const parts = [rect.top, rect.right, rect.bottom, rect.left].map(edge).join(" ");
    return `rect(${parts}${clipRoundCss(rect.round, input)})`;
  }
  if (shape.circle) {
    const circle = shape.circle;
    const radius = circle.radius !== undefined ? clipRadiusCss(circle.radius, input) : undefined;
    if (circle.radius !== undefined && radius === undefined) return undefined;
    const center = circle.center ? ` ${clipCenterCss(circle.center, input)}` : "";
    return `circle(${`${radius ?? ""}${center}`.trim()})`;
  }
  if (shape.ellipse) {
    const ellipse = shape.ellipse;
    const radiusX =
      ellipse.radiusX !== undefined ? clipRadiusCss(ellipse.radiusX, input) : undefined;
    const radiusY =
      ellipse.radiusY !== undefined ? clipRadiusCss(ellipse.radiusY, input) : undefined;
    if (ellipse.radiusX !== undefined && radiusX === undefined) return undefined;
    if (ellipse.radiusY !== undefined && radiusY === undefined) return undefined;
    let radii: string | undefined;
    if (radiusX !== undefined && radiusY !== undefined) radii = `${radiusX} ${radiusY}`;
    // One radial-size keyword sizes both axes in the source grammar; the CSS ellipse()
    // function accepts keywords only as a pair, so the single keyword serializes twice.
    else if (radiusX !== undefined && radiusX.includes("-side")) radii = `${radiusX} ${radiusX}`;
    else if (radiusY !== undefined && radiusY.includes("-side")) radii = `${radiusY} ${radiusY}`;
    else if (radiusX !== undefined || radiusY !== undefined) return undefined;
    const center = ellipse.center ? ` ${clipCenterCss(ellipse.center, input)}` : "";
    return `ellipse(${`${radii ?? ""}${center}`.trim()})`;
  }
  if (shape.polygon) {
    const polygon = shape.polygon;
    const points = (polygon.points ?? [])
      .map((point: Json) => `${clipLengthCss(point.x, input)} ${clipLengthCss(point.y, input)}`)
      .join(", ");
    if (!points) return undefined;
    const prefix = [
      polygon.fillRule ? String(polygon.fillRule) : undefined,
      polygon.round ? `round ${clipLengthCss(polygon.round, input)}` : undefined,
    ]
      .filter(Boolean)
      .join(" ");
    return `polygon(${prefix ? `${prefix}, ` : ""}${points})`;
  }
  if (shape.path) {
    const rule = shape.path.fillRule ? `${shape.path.fillRule}, ` : "";
    return `path(${rule}"${pathDataCss(shape.path.segments ?? [])}")`;
  }
  if (shape.boxPath) return boxPathCss(shape.boxPath, (length) => clipLengthCss(length, input));
  if (shape.ray) {
    const { angle, size, contain, center } = shape.ray;
    const parts = [`${angle}deg`];
    if (size) parts.push(clipBoxCss(String(size)));
    if (contain) parts.push("contain");
    if (center) parts.push(clipCenterCss(center, input));
    return `ray(${parts.join(" ")})`;
  }
  if (typeof shape.box === "string") return clipBoxCss(shape.box);
  return undefined;
}

// The model's clip list is an intersection; one CSS clip-path value is a single shape.
// A single entry serializes directly, with its reference box when the model names a
// non-default one. Several entries have no CSS equivalent: report the intersection as
// unsupported instead of dropping every clip but one or drawing the element unclipped.
// SVG 2 section 13 vector paint is written from the model's cascade winners only.
// A raw markup attribute or React inline-style entry never reaches the reconstructed
// element: the winner may be a stylesheet value that overrides the attribute, and an
// unproven winner must stay unpainted instead of guessing the raw text. The inline
// styles written here outrank every presentation attribute by construction, exactly
// like the real cascade treats the winner the model computed.
const VECTOR_PAINT_CSS_PROPERTIES = new Set([
  "fill",
  "fill-opacity",
  "stroke",
  "stroke-width",
  "stroke-linecap",
  "stroke-linejoin",
  "stroke-miterlimit",
  "stroke-dasharray",
  "stroke-dashoffset",
  "stroke-opacity",
]);

const VECTOR_PAINT_MODEL_PROPERTIES = new Map([
  ["fill", "fillPaint"],
  ["fill-opacity", "fillOpacity"],
  ["stroke", "strokePaint"],
  ["stroke-width", "strokeWidth"],
  ["stroke-linecap", "strokeLineCap"],
  ["stroke-linejoin", "strokeLineJoin"],
  ["stroke-miterlimit", "strokeMiterlimit"],
  ["stroke-dasharray", "strokeDashArray"],
  ["stroke-dashoffset", "strokeDashOffset"],
  ["stroke-opacity", "strokeOpacity"],
]);

// The model knows one element's paint cascade for one property when a typed
// declaration, an unmodeled winner or an unresolved winner names it. Only then may a
// raw source attribute or inline-style entry for that property be dropped: it is input
// to the cascade the model already decided, and copying it could paint a cascade loser
// or a value the cascade deliberately left unresolved. Without any evidence for the
// property the model is silent about it, and the validated copy is the only paint fact
// the element has; dropping it would erase paint nobody contradicted.
function vectorPaintEvidence(node: Json, cssProperty: string): boolean {
  const property = VECTOR_PAINT_MODEL_PROPERTIES.get(cssProperty);
  if (!property) return false;
  for (const declaration of (node.style ?? []) as Json[])
    if (declaration?.property === property) return true;
  for (const key of ["unmodeledStyle", "unresolvedStyle"] as const)
    for (const entry of (node[key] ?? []) as Json[])
      if (String(entry?.cssProperty ?? "").toLowerCase() === cssProperty) return true;
  return false;
}

function paintCss(value: Json | undefined): string | undefined {
  if (!value) return undefined;
  if (value.kind === "color") return String(value.css ?? value.value);
  if (value.kind !== "keyword") return undefined;
  const keyword = String(value.value).toLowerCase();
  // `none` and `currentcolor` are the only value keywords the union model emits for a
  // paint; the css-wide keywords are valid CSS for every property.
  if (
    keyword === "none" ||
    keyword === "currentcolor" ||
    keyword === "initial" ||
    keyword === "inherit" ||
    keyword === "unset" ||
    keyword === "revert" ||
    keyword === "revert-layer"
  )
    return keyword;
  return undefined;
}

function dashPatternCss(value: Json | undefined, input: Required<RenderInput>): string | undefined {
  if (!value) return undefined;
  if (value.kind === "keyword") {
    const keyword = String(value.value).toLowerCase();
    if (keyword === "none") return "none";
    return undefined;
  }
  if (value.kind !== "dashPattern") return undefined;
  const dashes = (value.dashes ?? []) as Json[];
  if (!dashes.length) return undefined;
  const parts = dashes.map((dash) => lengthCss(dash, input));
  if (parts.some((part) => part === undefined)) return undefined;
  return parts.join(" ");
}

function applyVectorPaint(
  style: CSSStyleDeclaration,
  values: StyleValues,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): void {
  const unsupported = (property: string, value: Json | undefined, reason: string) =>
    unresolved.push({
      property,
      text: `${property}: ${JSON.stringify(value?.value ?? value?.kind ?? "value")}`,
      reason,
    });
  const paint = (cssProperty: "fill" | "stroke", property: "fillPaint" | "strokePaint") => {
    const value = values[property];
    if (value === undefined) return;
    const css = paintCss(value);
    if (css !== undefined) {
      style.setProperty(cssProperty, css);
    } else {
      unsupported(property, value, `render-web cannot serialize this ${cssProperty} paint as CSS`);
    }
  };
  paint("fill", "fillPaint");
  paint("stroke", "strokePaint");
  const opacity = (cssProperty: string, property: "fillOpacity" | "strokeOpacity") => {
    const value = values[property];
    if (value?.kind !== "number" || !Number.isFinite(Number(value.value))) return;
    style.setProperty(cssProperty, String(value.value));
  };
  opacity("fill-opacity", "fillOpacity");
  opacity("stroke-opacity", "strokeOpacity");
  const width = scalarCss(values.strokeWidth, input);
  if (width !== undefined) style.setProperty("stroke-width", width);
  for (const [cssProperty, property] of [
    ["stroke-linecap", "strokeLineCap"],
    ["stroke-linejoin", "strokeLineJoin"],
  ] as const) {
    const keyword = keywordCss(values[property]);
    if (keyword !== undefined) style.setProperty(cssProperty, keyword);
  }
  const miter = values.strokeMiterlimit;
  if (miter?.kind === "number" && Number.isFinite(Number(miter.value))) {
    style.setProperty("stroke-miterlimit", String(miter.value));
  }
  const dashArray = values.strokeDashArray;
  if (dashArray !== undefined) {
    const css = dashPatternCss(dashArray, input);
    if (css !== undefined) {
      style.setProperty("stroke-dasharray", css);
    } else {
      unsupported(
        "strokeDashArray",
        dashArray,
        "render-web cannot serialize this dash pattern as a CSS stroke-dasharray",
      );
    }
  }
  const dashOffset = scalarCss(values.strokeDashOffset, input);
  if (dashOffset !== undefined) style.setProperty("stroke-dashoffset", dashOffset);
  // A marker is `none` or a same-document reference `#id` (SVG 2 §13.7.2).
  for (const [cssProperty, property] of [
    ["marker-start", "pathMarkerStart"],
    ["marker-mid", "pathMarkerMid"],
    ["marker-end", "pathMarkerEnd"],
  ] as const) {
    const marker = keywordCss(values[property]);
    if (marker === "none") style.setProperty(cssProperty, "none");
    else if (marker && /^#[A-Za-z_][\w-]*$/.test(marker))
      style.setProperty(cssProperty, `url(${marker})`);
    else if (values[property] !== undefined)
      unsupported(property, values[property], "a marker reference outside this document");
  }
}

/**
 * Marks a stroke on one side of its outline or a wavy stroke for `drawStrokesApart`, which
 * writes it as plain SVG once the page has laid out.
 */
function markStrokeApart(
  element: HTMLElement,
  values: StyleValues,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): void {
  const data = element.dataset;
  delete data.duiStrokeAlign;
  delete data.duiWaveAmplitude;
  delete data.duiWaveLength;
  const side = values.strokeAlignment;
  if (side?.kind === "number") {
    const number = Number(side.value);
    if (number === -1) data.duiStrokeAlign = "inside";
    else if (number === 1) data.duiStrokeAlign = "outside";
    else if (number !== 0)
      unresolved.push({
        property: "strokeAlignment",
        text: `strokeAlignment: ${number}`,
        reason: "a stroke between centred and one side has no plain SVG equivalent",
      });
  }
  // The lengths stay CSS text: `drawStrokesApart` resolves them on the element in every unit.
  const amplitude = values.strokeWaveAmplitude;
  const wavelength = values.strokeWaveLength;
  if (amplitude === undefined || wavelength === undefined) return;
  const amplitudeCss = scalarCss(amplitude, input);
  const wavelengthCss = scalarCss(wavelength, input);
  for (const [property, value, css] of [
    ["strokeWaveAmplitude", amplitude, amplitudeCss],
    ["strokeWaveLength", wavelength, wavelengthCss],
  ] as const)
    if (css === undefined)
      unresolved.push({
        property,
        text: `${property}: ${JSON.stringify(value.value ?? value.kind)}`,
        reason: "render-web cannot serialize this length as CSS",
      });
  if (amplitudeCss !== undefined && wavelengthCss !== undefined) {
    data.duiWaveAmplitude = amplitudeCss;
    data.duiWaveLength = wavelengthCss;
  }
}

/**
 * `pathTrimStart`, `pathTrimEnd` and `pathTrimOffset` (Core Animation `strokeStart` and
 * `strokeEnd`, Android `trimPath*`): only the part of the outline between the two fractions
 * of its length, moved by the offset, is stroked. With a path length of 1 (SVG 2 §9.4) one
 * dash covers that part, and its gap is longer than the whole outline. Platforms agree only
 * where nothing fills the outline, the offset does not wrap the part past an end, no dash
 * pattern is set and the outline is one subpath; anything else is reported.
 */
function applyPathTrim(element: HTMLElement, values: StyleValues, unresolved: UnresolvedIssue[]) {
  if (element.dataset.duiTrim !== undefined) {
    element.removeAttribute("pathLength");
    delete element.dataset.duiTrim;
  }
  const properties = ["pathTrimStart", "pathTrimEnd", "pathTrimOffset"] as const;
  const declared = properties.find((property) => values[property] !== undefined);
  if (!declared || !(element instanceof SVGGeometryElement)) return;
  const fraction = (property: (typeof properties)[number], absent: number) => {
    const value = values[property];
    if (value === undefined) return absent;
    return value.kind === "number" ? Number(value.value) : Number.NaN;
  };
  const start = fraction("pathTrimStart", 0);
  const end = fraction("pathTrimEnd", 1);
  const offset = fraction("pathTrimOffset", 0);
  if (start <= 0 && end >= 1 && offset === 0) return;
  const report = (reason: string) =>
    unresolved.push({
      property: declared,
      text: `${declared}: ${JSON.stringify(values[declared]?.value)}`,
      reason,
    });
  const fill = values.fillPaint;
  const dashes = values.strokeDashArray;
  const data = element.style.getPropertyValue("d") || element.getAttribute("d") || "";
  if (![start, end, offset].every(Number.isFinite)) report("the outline trim is unresolved");
  else if (start + offset < 0 || end + offset > 1)
    report("platforms wrap an offset trim past an end of the outline differently");
  else if (!(fill?.kind === "keyword" && fill.value === "none"))
    report("platforms trim a filled outline differently");
  else if (dashes !== undefined && !(dashes.kind === "keyword" && dashes.value === "none"))
    report("a trim cannot combine with a dash pattern");
  else if (element.hasAttribute("pathLength")) report("the outline has a path length of its own");
  else if ((data.match(/[Mm]/g)?.length ?? 0) > 1)
    report("a dash pattern restarts on every subpath");
  else if (end <= start) element.style.setProperty("stroke", "none");
  else {
    element.setAttribute("pathLength", "1");
    element.dataset.duiTrim = "";
    element.style.setProperty("stroke-dasharray", `${end - start} 2`);
    element.style.setProperty("stroke-dashoffset", String(-(start + offset)));
  }
}

/** The generated boxes the browser draws as pseudo-elements of their element. */
const PSEUDO_BOXES = [
  ["firstLetter", "first-letter"],
  ["firstLine", "first-line"],
] as const;

function applyClipShape(
  style: CSSStyleDeclaration,
  value: Json,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): void {
  const css = shapeCss(value, "clipShape", "clip-path", input, unresolved);
  if (css !== undefined) style.clipPath = css;
}

/** `wrapShape` as `shape-outside` (CSS Shapes 1 §6.1), the same shape grammar as a clip. */
function applyWrapShape(
  style: CSSStyleDeclaration,
  value: Json,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): void {
  if (value?.kind === "keyword") {
    style.setProperty("shape-outside", String(value.value));
    return;
  }
  const css = shapeCss(value, "wrapShape", "shape-outside", input, unresolved);
  if (css !== undefined) style.setProperty("shape-outside", css);
}

/** `imageCrop` as `object-view-box` (CSS Images 5), a rectangle shape with no box. */
function applyImageCrop(
  style: CSSStyleDeclaration,
  value: Json,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): void {
  if (value?.kind === "keyword") {
    style.setProperty("object-view-box", String(value.value));
    return;
  }
  const css = shapeCss(value, "imageCrop", "object-view-box", input, unresolved);
  if (css !== undefined) style.setProperty("object-view-box", css);
}

/** `boxShape` as CSS Borders 4 `border-shape`: one or two shapes, each with its box. */
function applyBoxShape(
  style: CSSStyleDeclaration,
  value: Json,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): void {
  if (value?.kind === "keyword") {
    style.setProperty("border-shape", String(value.value));
    return;
  }
  if (value?.kind !== "clipShape") return;
  const parts = (value.clips ?? []).map((clip: Json) => {
    const shape = clipShapeCss(clip.shape ?? {}, input);
    const box = clip.referenceBox ? clipBoxCss(String(clip.referenceBox)) : "";
    return shape === undefined ? undefined : `${shape}${box ? ` ${box}` : ""}`;
  });
  if (parts.length === 0 || parts.some((part: string | undefined) => part === undefined)) {
    unresolved.push({
      property: "boxShape",
      text: "box shape",
      reason: "the shape cannot be written as a CSS border-shape value",
    });
    return;
  }
  style.setProperty("border-shape", parts.join(" "));
}

/** One clip shape with its reference box in CSS, or `undefined` with the reason recorded. */
function shapeCss(
  value: Json,
  property: string,
  cssProperty: string,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): string | undefined {
  if (value?.kind !== "clipShape") return undefined;
  const clips = value.clips ?? [];
  if (clips.length === 0) return undefined;
  if (clips.length > 1) {
    unresolved.push({
      property,
      text: `${clips.length} clip shapes`,
      reason: `the intersection of several clip shapes is not expressible as one CSS ${cssProperty}`,
    });
    return undefined;
  }
  const clip = clips[0];
  const css = clipShapeCss(clip.shape ?? {}, input);
  const box = clip.referenceBox ? clipBoxCss(String(clip.referenceBox)) : undefined;
  if (css === undefined || (typeof clip.shape?.box === "string" && box)) {
    unresolved.push({
      property,
      text: "clip shape",
      reason: `clip shape cannot be serialized as a CSS ${cssProperty} value`,
    });
    return undefined;
  }
  return typeof clip.shape?.box === "string" ? css : [css, box].filter(Boolean).join(" ");
}

/**
 * A length in pixels as dui resolves it for the element's own text: the browser resolves it
 * on the element, so font units come from the element's own font and line height, root units
 * from the root, and a clamp from its least, preferred and largest lengths. A percentage is of
 * the element's font size.
 */
function ownLengthPx(
  value: Json,
  input: Required<RenderInput>,
  element: HTMLElement,
): number | undefined {
  const fontSize = elementFontSize(element);
  const css = (length: Json) =>
    length?.unit === "percent"
      ? `${(Number(length.value) / 100) * fontSize}px`
      : lengthCss(length, input);
  const text =
    value.kind === "clamp"
      ? `clamp(${css(value.min)}, ${css(value.preferred)}, ${css(value.max)})`
      : value.kind === "length"
        ? css(value)
        : scalarCss(value, input);
  return text === undefined ? undefined : elementLengthPx(element, text);
}

/** A CSS length resolved on the element, through a registered custom property. */
function elementLengthPx(element: HTMLElement, css: string): number | undefined {
  const name = "--dui-resolved-length";
  try {
    CSS.registerProperty({ name, syntax: "<length>", inherits: false, initialValue: "0px" });
  } catch {
    // Registered by an earlier pass.
  }
  element.style.setProperty(name, css);
  const resolved = element.style.getPropertyValue(name)
    ? Number.parseFloat(getComputedStyle(element).getPropertyValue(name))
    : Number.NaN;
  element.style.removeProperty(name);
  return Number.isFinite(resolved) ? resolved : undefined;
}

function elementFontSize(element: HTMLElement): number {
  return Number.parseFloat(window.getComputedStyle(element).fontSize) || 16;
}

const REPLACED_ELEMENT_TAGS = new Set([
  "img",
  "svg",
  "video",
  "audio",
  "canvas",
  "iframe",
  "object",
  "embed",
  "input",
  "textarea",
  "select",
]);
const REPLACED_SIZE_PROPERTIES = new Set([
  "width",
  "height",
  "minWidth",
  "maxWidth",
  "minHeight",
  "maxHeight",
]);

function missingReplacedDimension(values: StyleValues, property: "width" | "height"): boolean {
  const value = values[property];
  return value === undefined || (value.kind === "keyword" && value.value === "auto");
}

// A winning but unproven sizing declaration is not the same as no sizing declaration.
// In a real browser an omitted SVG size falls back to the default object size or to
// ratio/container negotiation. Keep the whole replaced size at the renderer's unknown
// zero representation instead of letting the browser invent that fallback.
function unprovenReplacedSizeReason(
  node: Json,
  values: StyleValues,
  unresolved: UnresolvedIssue[],
): string | undefined {
  const tag = String(node.tag ?? "").toLowerCase();
  if (!REPLACED_ELEMENT_TAGS.has(tag)) return undefined;
  const properties = new Set(unresolved.map((issue) => issue.property));
  for (const property of REPLACED_SIZE_PROPERTIES) {
    if (properties.has(property) && values[property]?.kind !== "cssText")
      return `${property} is not a proven length`;
  }
  if (
    properties.has("aspectRatio") &&
    (missingReplacedDimension(values, "width") || missingReplacedDimension(values, "height"))
  )
    return "aspect-ratio is not proven";
  return undefined;
}

type HtmlNonNegativeInteger =
  | { kind: "value"; value: number }
  | { kind: "invalid" }
  | { kind: "unproven" };

// HTML reflects canvas dimensions as `unsigned long`; reflection uses the inclusive
// range 0..=2^31-1. Larger attribute integers are syntactically valid, but finite
// canvas implementations do not prove that they use the mathematical value as the
// bitmap dimension. They must not fall back to the default because they are not
// parse errors; the dependent fit stays unproven instead.
const MAX_PROVEN_CANVAS_DIMENSION = 2147483647;

function htmlNonNegativeInteger(value: unknown): HtmlNonNegativeInteger {
  const text = String(value);
  let index = 0;
  while (index < text.length && /[\t\n\f\r ]/.test(text[index])) index += 1;
  let negative = false;
  if (text[index] === "+") index += 1;
  else if (text[index] === "-") {
    negative = true;
    index += 1;
  }
  const firstDigit = index;
  while (index < text.length && text[index] >= "0" && text[index] <= "9") index += 1;
  if (index === firstDigit) return { kind: "invalid" };
  let parsed = 0;
  let outsideProvenRange = false;
  for (const digit of text.slice(firstDigit, index)) {
    if (outsideProvenRange) continue;
    const next = parsed * 10 + digit.charCodeAt(0) - 48;
    if (next > MAX_PROVEN_CANVAS_DIMENSION) outsideProvenRange = true;
    else parsed = next;
  }
  if (negative) {
    return parsed === 0 && !outsideProvenRange ? { kind: "value", value: 0 } : { kind: "invalid" };
  }
  return outsideProvenRange ? { kind: "unproven" } : { kind: "value", value: parsed };
}

function canvasBitmapDimension(
  node: Json,
  scope: RenderScope,
  property: "width" | "height",
  fallback: number,
): number | undefined {
  const attribute = node.props?.[property] as Json | undefined;
  if (attribute === undefined) return fallback;
  const value = evaluateExpr(attribute, scope);
  if (value === undefined || value === null) return undefined;
  if (typeof value === "boolean") return fallback;
  const parsed = htmlNonNegativeInteger(value);
  if (parsed.kind === "invalid") return fallback;
  return parsed.kind === "value" ? parsed.value : undefined;
}

function provenReplacedNaturalDimensions(
  node: Json,
  scope: RenderScope,
): { width: number; height: number } | undefined {
  const tag = String(node.tag ?? "").toLowerCase();
  if (tag === "canvas") {
    const width = canvasBitmapDimension(node, scope, "width", 300);
    const height = canvasBitmapDimension(node, scope, "height", 150);
    return width && height ? { width, height } : undefined;
  }
  if (tag !== "img" && tag !== "video") return undefined;
  const width = positiveLengthValue(evaluateExpr(node.props?.intrinsicWidth as Json, scope));
  const height = positiveLengthValue(evaluateExpr(node.props?.intrinsicHeight as Json, scope));
  return width && height ? { width, height } : undefined;
}

// CSS Images 3 §4.3 sizes the concrete object before §4.5/§4.6 fit and position it.
// `fill` always uses the element's own content box, but the other fits need natural-size
// evidence. Never let the browser invent that evidence for the model: without it the fit
// stays unresolved and neither half of the fitted placement is applied.
function applyReplacedContentFit(
  element: HTMLElement,
  node: Json,
  values: StyleValues,
  input: Required<RenderInput>,
  scope: RenderScope,
  unresolved: UnresolvedIssue[],
): void {
  const tag = String(node.tag ?? "").toLowerCase();
  if (!REPLACED_ELEMENT_TAGS.has(tag)) return;
  const fitValue = values.replacedContentFit;
  const positionValue = values.replacedContentPosition;
  const fitDeclared = (node.style ?? []).some(
    (declaration: Json) =>
      declaration.property === "replacedContentFit" &&
      conditionActive(declaration.when, element, scope),
  );
  let fit = keywordCss(fitValue);
  if (!fitDeclared && !positionValue) return;
  // Flutter `BoxFit.fitWidth` and `fitHeight`: one uniform scale that makes that side meet
  // the box's, which is `contain` where it is the smaller side ratio and `cover` where it is
  // the larger. It needs the box's pixel size and the natural size.
  if (fit === "fit-width" || fit === "fit-height") {
    const natural = provenReplacedNaturalDimensions(node, scope);
    const side = (property: string) =>
      values[property]?.kind === "length" && values[property]?.unit === "px"
        ? Number(values[property]?.value)
        : Number.NaN;
    const across = natural ? side("width") / natural.width : Number.NaN;
    const down = natural ? side("height") / natural.height : Number.NaN;
    const own = fit === "fit-width" ? across : down;
    fit =
      across > 0 && down > 0 ? (own <= Math.min(across, down) ? "contain" : "cover") : undefined;
    if (!fit) {
      unresolved.push({
        property: "replacedContentFit",
        text: keywordCss(fitValue) ?? "",
        reason: "fitting one side needs the box's pixel size and the natural size",
      });
      return;
    }
  }
  // Positioning depends on the concrete object size chosen by the fit. When a declared
  // fit itself is unresolved or outside the closed vocabulary, do not fall back to the
  // initial fill silently and paint half of the dependent placement.
  if (fitDeclared && (!fit || !["fill", "contain", "cover", "none", "scale-down"].includes(fit))) {
    unresolved.push({
      property: "replacedContentFit",
      text: fit ?? "",
      reason: "this fit has no CSS object-fit",
    });
    return;
  }
  const effectiveFit = fit ?? "fill";
  if (effectiveFit !== "fill" && !provenReplacedNaturalDimensions(node, scope)) {
    unresolved.push({
      property: "replacedContentFit",
      text: effectiveFit,
      reason: `replaced content natural dimensions are unproven; ${effectiveFit} cannot resolve the concrete object size`,
    });
    return;
  }
  if (fit) element.style.objectFit = fit;
  if (positionValue?.kind === "position") {
    element.style.objectPosition = fillPositionCss(positionValue, input);
  }
}

function neutralizeUnprovenReplacedSize(
  element: HTMLElement,
  node: Json,
  values: StyleValues,
  unresolved: UnresolvedIssue[],
): void {
  const reason = unprovenReplacedSizeReason(node, values, unresolved);
  if (!reason) return;
  element.style.width = "0px";
  element.style.height = "0px";
  element.style.minWidth = "0px";
  element.style.minHeight = "0px";
  element.style.maxWidth = "0px";
  element.style.maxHeight = "0px";
  element.style.removeProperty("aspect-ratio");
  unresolved.push({
    property: "replacedSize",
    text: `replaced element size is unknown: ${reason}`,
    reason,
  });
}

type MulticolState = {
  container: Record<string, string>;
  children: Map<HTMLElement, Record<string, string>>;
};

const MULTICOL_STATES = new WeakMap<HTMLElement, MulticolState>();

function numericStyleNumber(value: Json | undefined): number | undefined {
  return value?.kind === "number" && Number.isFinite(Number(value.value))
    ? Number(value.value)
    : undefined;
}

function multicolLengthCss(
  value: Json | undefined,
  input: Required<RenderInput>,
): string | undefined {
  if (value?.kind !== "length" && value?.kind !== "clamp") return undefined;
  return scalarCss(value, input);
}

function resolveMulticolLength(
  container: HTMLElement,
  cssText: string | undefined,
): number | undefined {
  if (!cssText || !CSS.supports("width", cssText)) return undefined;
  const probe = document.createElement("div");
  probe.style.cssText =
    "display:block;visibility:hidden;height:0;margin:0;padding:0;border:0;overflow:hidden;";
  probe.style.width = cssText;
  if (!probe.style.getPropertyValue("width")) return undefined;
  container.append(probe);
  const width = probe.getBoundingClientRect().width;
  probe.remove();
  return Number.isFinite(width) && width >= 0 ? width : undefined;
}

const CSS_BORDER_BOX = "border-box";

function cssPixels(css: string | undefined): number {
  return Number.parseFloat(css ?? "0") || 0;
}

function inlineStyles(element: HTMLElement, properties: string[]): Record<string, string> {
  const out: Record<string, string> = {};
  for (const property of properties) out[property] = element.style.getPropertyValue(property);
  return out;
}

function restoreInlineStyles(element: HTMLElement, values: Record<string, string>): void {
  for (const [property, value] of Object.entries(values))
    element.style.setProperty(property, value);
}

function resetMulticolContainer(container: HTMLElement): void {
  const state = MULTICOL_STATES.get(container);
  if (!state) return;
  restoreInlineStyles(container, state.container);
  for (const [child, values] of state.children) restoreInlineStyles(child, values);
  MULTICOL_STATES.delete(container);
}

function multicolColumnCountWidth(
  availableWidth: number,
  count: number | undefined,
  width: number | undefined,
  gap: number,
): [number, number] | undefined {
  if (count === undefined && width === undefined) return undefined;
  const denominator = Math.max(0, (width ?? 0) + gap);
  const fit = denominator <= 0 ? 1 : Math.max(1, Math.floor((availableWidth + gap) / denominator));
  const usedCount =
    count !== undefined && width !== undefined
      ? Math.max(1, Math.min(Math.round(count), fit))
      : count !== undefined
        ? Math.max(1, Math.round(count))
        : fit;
  return [usedCount, Math.max(0, (availableWidth + gap) / usedCount - gap)];
}

function appendDatasetReason(element: HTMLElement, reason: string): void {
  const parts = (element.dataset.duiUnresolved ?? "").split(" | ").filter(Boolean);
  if (!parts.includes(reason)) parts.push(reason);
  element.dataset.duiUnresolved = parts.join(" | ");
  element.classList.add("dui-unresolved");
}

function markMulticolUnsupported(
  container: HTMLElement,
  reason: string,
  child?: HTMLElement,
): void {
  container.dataset.duiMulticolUnresolved = reason;
  appendDatasetReason(container, reason);
  if (child) appendDatasetReason(child, reason);
}

function nonIdentityZoomInChain(element: HTMLElement): boolean {
  for (let current: HTMLElement | null = element; current; current = current.parentElement) {
    const zoom = Number.parseFloat(getComputedStyle(current).zoom);
    if (!Number.isFinite(zoom) || Math.abs(zoom - 1) > 1e-6) return true;
  }
  return false;
}

/**
 * Places whole, unfragmented block children into multicol columns by hand, only with
 * `nativeColumns: false`: fragmentation cases keep their normal boxes and are marked
 * unresolved. By default the browser's own columns and fragmentation draw them.
 */
function layoutMulticolContainers(root: ParentNode): void {
  const containers = [
    ...root.querySelectorAll<HTMLElement>("[data-dui-multicol-count], [data-dui-multicol-width]"),
  ];
  for (const container of containers) resetMulticolContainer(container);
  for (const container of containers) {
    delete container.dataset.duiMulticolUnresolved;
    const count = Number.parseFloat(container.dataset.duiMulticolCount ?? "");
    const width = resolveMulticolLength(container, container.dataset.duiMulticolWidth);
    if (container.dataset.duiMulticolWidth !== undefined && width === undefined) {
      markMulticolUnsupported(container, "multi-column width could not be resolved");
      continue;
    }
    const fill = container.dataset.duiMulticolFill || "balance";
    if (!(fill === "balance" || fill === "balance-all")) {
      markMulticolUnsupported(container, "column-fill auto requires sequential fragmentation");
      continue;
    }
    const computed = getComputedStyle(container);
    if (!["block", "inline-block", "list-item", "flow-root"].includes(computed.display)) {
      markMulticolUnsupported(
        container,
        "multi-column layout applies only to block containers here",
      );
      continue;
    }
    if (container.style.getPropertyValue("height")) {
      markMulticolUnsupported(container, "a definite multicol height constrains fragmentation");
      continue;
    }
    const borderLeft = cssPixels(computed.borderLeftWidth);
    const borderTop = cssPixels(computed.borderTopWidth);
    const borderBottom = cssPixels(computed.borderBottomWidth);
    const paddingLeft = cssPixels(computed.paddingLeft);
    const paddingRight = cssPixels(computed.paddingRight);
    const paddingTop = cssPixels(computed.paddingTop);
    const paddingBottom = cssPixels(computed.paddingBottom);
    const contentWidth = Math.max(0, container.clientWidth - paddingLeft - paddingRight);
    const gapValue = container.dataset.duiMulticolGap;
    const resolvedGap = resolveMulticolLength(container, gapValue);
    if (gapValue !== undefined && resolvedGap === undefined) {
      markMulticolUnsupported(container, "multi-column gap could not be resolved");
      continue;
    }
    const gap = resolvedGap ?? (cssPixels(computed.fontSize) || 16);
    const columns = multicolColumnCountWidth(
      contentWidth,
      Number.isFinite(count) ? count : undefined,
      Number.isFinite(width) ? width : undefined,
      gap,
    );
    if (!columns) continue;
    const [columnCount, columnWidth] = columns;
    if (columnCount <= 1) continue;
    const childElements = [...container.children].filter(
      (child): child is HTMLElement =>
        child instanceof HTMLElement && !child.classList.contains("dui-unresolved-label"),
    );
    const whitespaceOnlyText = [...container.childNodes].every(
      (node) => node.nodeType !== Node.TEXT_NODE || !(node.textContent ?? "").trim(),
    );
    if (!whitespaceOnlyText || childElements.length === 0) {
      markMulticolUnsupported(container, "text or anonymous content would fragment across columns");
      continue;
    }
    if (childElements.some(nonIdentityZoomInChain)) {
      markMulticolUnsupported(container, "multi-column measurement under zoom is not proven");
      continue;
    }
    let unsupported = false;
    for (const child of childElements) {
      const childComputedStyle = getComputedStyle(child);
      const childDisplay = childComputedStyle.display;
      const childPosition = childComputedStyle.position;
      const monolithicTags = [
        "IMG",
        "SVG",
        "VIDEO",
        "AUDIO",
        "CANVAS",
        "IFRAME",
        "OBJECT",
        "EMBED",
        "INPUT",
        "TEXTAREA",
        "SELECT",
      ];
      const monolithic =
        monolithicTags.includes(child.tagName) ||
        monolithicTags.includes(child.dataset.duiReplacedTag ?? "");
      const avoid = ["avoid", "avoid-column"].includes(child.dataset.duiBreakInside ?? "");
      if (child.dataset.duiColumnSpan === "all") {
        markMulticolUnsupported(
          container,
          "column-span all is not representable without fragmentation",
          child,
        );
        unsupported = true;
      } else if (
        child.hasAttribute("data-dui-multicol-count") ||
        child.hasAttribute("data-dui-multicol-width")
      ) {
        markMulticolUnsupported(container, "nested multi-column layout", child);
        unsupported = true;
      } else if (!(avoid || monolithic)) {
        markMulticolUnsupported(
          container,
          "breakable block content would fragment across columns",
          child,
        );
        unsupported = true;
      } else if (
        !["block", "flow-root", "list-item"].includes(childDisplay) ||
        childPosition !== "static"
      ) {
        markMulticolUnsupported(
          container,
          "only static in-flow block-level children are proven",
          child,
        );
        unsupported = true;
      } else if (
        cssPixels(childComputedStyle.marginTop) < 0 ||
        cssPixels(childComputedStyle.marginBottom) < 0
      ) {
        markMulticolUnsupported(container, "negative vertical child margins are not proven", child);
        unsupported = true;
      }
    }
    if (unsupported) continue;

    const state: MulticolState = {
      container: inlineStyles(container, ["height", "overflow", "column-count", "column-width"]),
      children: new Map(),
    };
    MULTICOL_STATES.set(container, state);
    container.style.setProperty("column-count", "auto", "important");
    container.style.setProperty("column-width", "auto", "important");
    void container.offsetHeight;
    const originalContentWidth = contentWidth;
    for (const child of childElements) {
      state.children.set(child, inlineStyles(child, ["position", "left", "top", "width"]));
      const childComputed = getComputedStyle(child);
      const marginLeft = cssPixels(childComputed.marginLeft);
      const marginRight = cssPixels(childComputed.marginRight);
      const automatic =
        !child.style.getPropertyValue("width") && child.offsetWidth >= originalContentWidth - 1;
      if (automatic) {
        const borderBox = Math.max(0, columnWidth - marginLeft - marginRight);
        const inset =
          childComputed.boxSizing === CSS_BORDER_BOX
            ? 0
            : cssPixels(childComputed.paddingLeft) +
              cssPixels(childComputed.paddingRight) +
              cssPixels(childComputed.borderLeftWidth) +
              cssPixels(childComputed.borderRightWidth);
        child.style.width = `${Math.max(0, borderBox - inset)}px`;
      }
    }
    // Force the width pass to settle before measuring child heights.
    void container.offsetHeight;
    const containerRect = container.getBoundingClientRect();
    const contentX = containerRect.left + borderLeft + paddingLeft;
    const contentY = containerRect.top + borderTop + paddingTop;
    const measurements = childElements.map((child, index) => {
      const childComputed = getComputedStyle(child);
      return {
        child,
        index,
        rect: child.getBoundingClientRect(),
        marginLeft: cssPixels(childComputed.marginLeft),
        marginTop: cssPixels(childComputed.marginTop),
        marginBottom: cssPixels(childComputed.marginBottom),
        height: child.offsetHeight,
      };
    });
    const verticalGap = (previousBottom: number, nextTop: number) =>
      Math.max(previousBottom, nextTop);
    const distribute = (limit: number) => {
      const assignments = new Map<HTMLElement, { column: number; y: number }>();
      let column = 0;
      let columnBottom = 0;
      let maximum = 0;
      let overflowed = false;
      let hasItem = false;
      let previousBottom = 0;
      for (const item of measurements) {
        let itemY = hasItem
          ? columnBottom + verticalGap(previousBottom, item.marginTop)
          : item.index === 0
            ? Math.max(0, item.marginTop)
            : 0;
        let nextBottom = itemY + item.height;
        if (nextBottom > limit + 0.0001) {
          if (hasItem && column + 1 < columnCount) {
            column += 1;
            itemY = 0;
            nextBottom = item.height;
          } else {
            overflowed = true;
          }
        }
        if (nextBottom > limit + 0.0001) overflowed = true;
        assignments.set(item.child, { column, y: itemY });
        columnBottom = nextBottom;
        maximum = Math.max(maximum, columnBottom);
        previousBottom = item.marginBottom;
        hasItem = true;
      }
      return { assignments, maximum, overflowed };
    };
    const singleColumnHeight = measurements.reduce((sum, item) => {
      const margin =
        item.index === 0
          ? Math.max(0, item.marginTop)
          : verticalGap(measurements[item.index - 1].marginBottom, item.marginTop);
      return sum + margin + item.height;
    }, 0);
    let low = measurements.reduce(
      (maximum, item) =>
        Math.max(maximum, item.height + (item.index === 0 ? Math.max(0, item.marginTop) : 0)),
      0,
    );
    let high = Math.max(singleColumnHeight, low);
    for (let iteration = 0; iteration < 48; iteration += 1) {
      const middle = (low + high) / 2;
      if (distribute(middle).overflowed) low = middle;
      else high = middle;
    }
    const { assignments, maximum: maximumColumnHeight } = distribute(high);
    for (const item of measurements) {
      const assignment = assignments.get(item.child);
      if (!assignment) continue;
      const targetX = contentX + assignment.column * (columnWidth + gap) + item.marginLeft;
      const targetY = contentY + assignment.y;
      item.child.style.position = "relative";
      item.child.style.left = `${targetX - item.rect.left}px`;
      item.child.style.top = `${targetY - item.rect.top}px`;
    }
    const contentHeight = maximumColumnHeight;
    const cssHeight =
      computed.boxSizing === CSS_BORDER_BOX
        ? contentHeight + paddingTop + paddingBottom + borderTop + borderBottom
        : contentHeight;
    container.style.height = `${cssHeight}px`;
    container.style.overflow = "visible";
  }
}

const MARKER_FONT_PROPERTIES = [
  ["family", "--dui-marker-font-family", "font-family"],
  ["size", "--dui-marker-font-size", "font-size"],
  ["weight", "--dui-marker-font-weight", "font-weight"],
  ["style", "--dui-marker-font-style", "font-style"],
  ["letterSpacing", "--dui-marker-letter-spacing", "letter-spacing"],
  ["lineHeight", "--dui-marker-line-height", "line-height"],
  ["whiteSpace", "--dui-marker-white-space", "white-space"],
  ["textTransform", "--dui-marker-text-transform", "text-transform"],
  ["variantNumeric", "--dui-marker-variant-numeric", "font-variant-numeric"],
] as const;

function listMarkerIssue(unresolved: UnresolvedIssue[], text: string, reason: string): void {
  if (!unresolved.some((issue) => issue.property === "listMarker" && issue.reason === reason))
    unresolved.push({ property: "listMarker", text, reason });
}

function listMarkerFontVariables(
  font: Json | undefined,
  input: Required<RenderInput>,
): { variables?: [string, string][]; reason?: string } {
  if (!font || typeof font !== "object") return { reason: "marker font evidence is missing" };
  if (font.kind === "unresolved")
    return { reason: String(font.reason ?? "marker font is unresolved") };
  if (font.kind !== "resolved")
    return { reason: `marker font kind ${String(font.kind)} is unsupported` };
  const variables: [string, string][] = [];
  for (const [field, variable, cssProperty] of MARKER_FONT_PROPERTIES) {
    const value = font[field] as Json | undefined;
    const css = scalarCss(value, input);
    if (!css || !CSS.supports(cssProperty, css))
      return {
        reason: `marker ${cssProperty} is unsupported by this renderer`,
      };
    variables.push([variable, css]);
  }
  return { variables };
}

function applyListMarker(
  element: HTMLElement,
  marker: Json | undefined,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): void {
  // The model owns marker generation. Suppress the browser's inherited UA marker even
  // when this renderer cannot draw the modeled replacement.
  element.style.setProperty("list-style-type", "none");
  if (!marker || typeof marker !== "object") {
    if (element.tagName.toLowerCase() === "li") {
      listMarkerIssue(
        unresolved,
        "list marker evidence",
        "list marker evidence is missing for a list item",
      );
    }
    return;
  }

  const content = marker.content as Json | undefined;
  if (!content || typeof content !== "object") {
    listMarkerIssue(unresolved, "list marker content", "list marker content evidence is missing");
    return;
  }
  if (content.kind === "none") return;
  if (content.kind === "unresolved") {
    listMarkerIssue(
      unresolved,
      "list marker content",
      String(content.reason ?? "list marker content is unresolved"),
    );
    return;
  }
  if (content.kind === "image") {
    const image = content.image as Json | undefined;
    const css = image?.paint ? fillPaintCss(image.paint, input) : undefined;
    if (css) {
      element.style.setProperty("list-style-image", css);
      element.style.setProperty(
        "list-style-position",
        (marker.position as Json | undefined)?.kind === "inside" ? "inside" : "outside",
      );
      return;
    }
    listMarkerIssue(
      unresolved,
      "list marker image",
      "list marker images are unsupported by this renderer",
    );
    return;
  }
  if (content.kind !== "text" || typeof content.text !== "string") {
    listMarkerIssue(
      unresolved,
      "list marker content",
      `list marker content kind ${String(content.kind)} is unsupported by this renderer`,
    );
    return;
  }
  if (!content.text) return;

  const position = marker.position as Json | undefined;
  const positionKeyword =
    position?.kind === "inside" || position?.kind === "outside" ? String(position.kind) : undefined;
  if (!positionKeyword) {
    listMarkerIssue(
      unresolved,
      "list marker position",
      String(position?.reason ?? "list marker position is not proven"),
    );
    return;
  }
  element.style.setProperty("list-style-position", positionKeyword);
  const font = listMarkerFontVariables(marker.font as Json | undefined, input);
  if (!font.variables) {
    listMarkerIssue(
      unresolved,
      "list marker font",
      font.reason ?? "list marker font is unresolved",
    );
    return;
  }
  const color = scalarCss(marker.color as Json | undefined, input);
  if (marker.color && (!color || !CSS.supports("color", color))) {
    listMarkerIssue(
      unresolved,
      "list marker color",
      "list marker color is unsupported by this renderer",
    );
    return;
  }

  element.setAttribute("data-dui-marker-font", "resolved");
  for (const [variable, css] of font.variables) element.style.setProperty(variable, css);
  if (color) element.style.setProperty("--dui-marker-color", color);

  const symbolicTexts: Record<string, string> = {
    disc: "\u2022 ",
    circle: "\u25e6 ",
    square: "\u25aa ",
  };
  const counterStyle = typeof content.counterStyle === "string" ? content.counterStyle : undefined;
  if (counterStyle && symbolicTexts[counterStyle] === content.text) {
    // Symbolic predefined styles intentionally have UA-chosen glyph geometry. The
    // expanded model supplies the identity; the browser supplies that UA geometry.
    // Counter values cannot affect these cyclic styles, so this does not recalculate
    // any evidence the model already owns.
    element.style.setProperty("list-style-type", counterStyle);
    return;
  }
  element.setAttribute("data-dui-marker-content", content.text);
}

// A childless package boundary is only a presence-unproven placeholder: the package may render no
// host element at all, so it must never masquerade as solid UI. Proven geometry still applies —
// it is the best available evidence for where the host would be — but every declaration that
// paints solid pixels is cleared so the box stays an outline with its reason.
function clearSolidPaint(element: HTMLElement): void {
  const style = element.style;
  style.backgroundImage = "none";
  style.backgroundColor = "transparent";
  style.borderImage = "none";
  style.borderColor = "transparent";
  style.outlineColor = "transparent";
  style.boxShadow = "none";
  style.textShadow = "none";
  style.filter = "none";
  style.backdropFilter = "none";
  style.caretColor = "transparent";
  style.fill = "none";
  style.stroke = "none";
  style.opacity = "";
  style.visibility = "visible";
}

/**
 * The model's line spacing lies between two lines only. A taller CSS line also adds half of it
 * above the first line and below the last one, so a block of text takes those halves back.
 */
function applyLineSpacing(element: HTMLElement, base: string, spacing: string): void {
  const { style } = element;
  const computed = getComputedStyle(element);
  style.lineHeight = base;
  const lineHeight = Number.parseFloat(computed.lineHeight);
  style.lineHeight = `calc(${base} + ${spacing})`;
  const half = (Number.parseFloat(computed.lineHeight) - lineHeight) / 2;
  const text = [...element.childNodes].some((node) => node.nodeType === Node.TEXT_NODE);
  if (
    !half ||
    !text ||
    !["block", "inline-block", "list-item", "flow-root"].includes(computed.display)
  )
    return;
  element.dataset.duiLineSpacing = "";
  style.setProperty("--dui-half-line-spacing", `${-half}px`);
}

/** A model elevation of zero, or a keyword: nothing to draw. */
function isSurfaceElevation(value: Json): boolean {
  return value.kind === "keyword" || (value.kind === "length" && Number(value.value) === 0);
}

function applyResolvedStyle(
  element: HTMLElement,
  values: StyleValues,
  input: Required<RenderInput>,
  roleDefault?: string,
  unresolved: UnresolvedIssue[] = [],
  marker?: Json,
): void {
  const style = element.style;
  style.cssText = "";
  if (roleDefault === "scroll") style.overflow = "auto";

  // A value the browser does not parse would vanish without a trace; it is reported instead.
  const write = (cssProperty: string, css: string, property: string) => {
    if (CSS.supports(cssProperty, css)) style.setProperty(cssProperty, css);
    else
      unresolved.push({
        property,
        text: `${cssProperty}: ${css}`,
        reason: `this browser has no such ${cssProperty} value`,
      });
  };
  const setLength = (cssProperty: string, property: string) => {
    const css = scalarCss(values[property], input);
    if (css !== undefined && LENGTH_PROPERTIES.has(property)) write(cssProperty, css, property);
  };
  const setSize = (cssProperty: string, property: string) => {
    // A largest size of `auto` sets no limit, as `none` does.
    const unlimited = cssProperty.startsWith("max-") && keywordCss(values[property]) === "auto";
    const css = unlimited ? "none" : sizeCss(values[property], input);
    if (css !== undefined) write(cssProperty, css, property);
  };
  const setNumber = (cssProperty: string, property: string) => {
    const value = values[property];
    if (value?.kind === "number") write(cssProperty, String(value.value), property);
  };
  const setColor = (cssProperty: string, property: string) => {
    const value = values[property];
    if (value?.kind === "color") write(cssProperty, String(value.css ?? value.value), property);
    else if (value?.kind === "cssText") write(cssProperty, value.value, property);
    else if (value?.kind === "keyword" && value.value === "inherit")
      style.setProperty(cssProperty, "inherit");
  };
  const setKeyword = (cssProperty: string, property: string) => {
    const keyword = keywordCss(values[property]);
    if (keyword !== undefined) write(cssProperty, keyword, property);
  };

  setKeyword("display", "display");
  setKeyword("float", "float");
  setKeyword("clear", "clear");
  const direction = keywordCss(values.direction);
  if (
    direction === "row" ||
    direction === "column" ||
    direction === "row-reverse" ||
    direction === "column-reverse"
  ) {
    if (!values.display) style.display = "flex";
    style.flexDirection = direction;
  } else if (direction === "overlay") {
    style.display = "grid";
    element.classList.add("dui-overlay");
  } else {
    element.classList.remove("dui-overlay");
  }

  if (values.gridColumnMinimum) {
    const keyword = keywordCss(values.gridColumnMinimum);
    const minimum = keyword === "single" ? "0px" : scalarCss(values.gridColumnMinimum, input);
    if (minimum) {
      const maximum = keyword === "single" ? "1fr" : "1fr";
      style.gridTemplateColumns = `repeat(${keyword === "single" ? "1" : "auto-fit"}, minmax(${minimum}, ${maximum}))`;
    }
  }
  setNumber("order", "order");
  setKeyword("overflow-x", "overflowX");
  setKeyword("overflow-y", "overflowY");
  // CSS Scrollbars 1 and CSS Overflow 3 §5: the modeled scroll-indicator values are
  // the web input concepts themselves, so they map back onto their CSS properties.
  setKeyword("scrollbar-width", "scrollbarWidth");
  setKeyword("scrollbar-gutter", "scrollbarGutter");
  const scrollbarColor = values.scrollbarColor;
  if (scrollbarColor?.kind === "keyword") {
    style.setProperty("scrollbar-color", String(scrollbarColor.value));
  } else if (scrollbarColor?.kind === "scrollbarColor") {
    const thumb = String(scrollbarColor.thumbCss ?? scrollbarColor.thumb);
    const track = String(scrollbarColor.trackCss ?? scrollbarColor.track);
    style.setProperty("scrollbar-color", `${thumb} ${track}`);
  }

  const align = keywordCss(values.alignItems);
  if (align)
    style.alignItems = align === "start" ? "flex-start" : align === "end" ? "flex-end" : align;
  const justify = keywordCss(values.justifyContent);
  if (justify) {
    const css = justify
      .replace(/^start$/, "flex-start")
      .replace(/^end$/, "flex-end")
      .replace(/([a-z])([A-Z])/g, "$1-$2")
      .toLowerCase();
    style.justifyContent = css;
  }
  const alignmentCss = (property: string, flexEdges: boolean): string | undefined => {
    const keyword = keywordCss(values[property]);
    if (!keyword) return undefined;
    const edges = flexEdges
      ? keyword.replace(/^start$/, "flex-start").replace(/^end$/, "flex-end")
      : keyword;
    return edges.replace(/([a-z])([A-Z])/g, "$1-$2").toLowerCase();
  };
  for (const [cssProperty, property, flexEdges] of [
    ["justify-items", "justifyItems", false],
    ["justify-self", "justifySelf", false],
    ["align-self", "alignSelf", true],
    ["align-content", "alignContent", true],
  ] as const) {
    const css = alignmentCss(property, flexEdges);
    if (css) style.setProperty(cssProperty, css);
  }
  // CSS Flexbox 2 writes the direction and the balancing as two words.
  if (keywordCss(values.wrap) === "balance-reverse")
    write("flex-wrap", "wrap-reverse balance", "wrap");
  else setKeyword("flex-wrap", "wrap");
  setNumber("flex-grow", "grow");
  setNumber("flex-shrink", "shrink");
  const basis = flexBasisCss(values.flexBasis, input);
  if (basis) style.flexBasis = basis;

  setLength("row-gap", "rowGap");
  setLength("column-gap", "columnGap");
  setLength("gap", "gap");
  // The model's start and end spacing sides are the left and right sides, ordered by the
  // direction, in every writing mode; only in a horizontal line are they the inline ones.
  const vertical = !["horizontal-tb", undefined].includes(keywordCss(values.writingMode));
  const rtl = keywordCss(values.writingDirection) === "rtl";
  const sideCss = (prefix: string, start: boolean) =>
    vertical
      ? `${prefix}-${start !== rtl ? "left" : "right"}`
      : `${prefix}-inline-${start ? "start" : "end"}`;
  setLength("padding-top", "paddingTop");
  setLength("padding-bottom", "paddingBottom");
  setLength(sideCss("padding", true), "paddingStart");
  setLength(sideCss("padding", false), "paddingEnd");
  for (const [cssProperty, property] of [
    ["margin-top", "marginTop"],
    ["margin-bottom", "marginBottom"],
    [sideCss("margin", true), "marginStart"],
    [sideCss("margin", false), "marginEnd"],
  ]) {
    const keyword = keywordCss(values[property]);
    const css = keyword ?? scalarCss(values[property], input);
    if (css !== undefined) style.setProperty(cssProperty, css);
  }

  setSize("width", "width");
  setSize("height", "height");
  setSize("min-width", "minWidth");
  setSize("max-width", "maxWidth");
  setSize("min-height", "minHeight");
  setSize("max-height", "maxHeight");
  setNumber("aspect-ratio", "aspectRatio");

  setColor("color", "color");
  setColor("background-color", "background");
  setColor("border-color", "borderColor");
  setNumber("opacity", "opacity");
  setNumber("zoom", "zoom");
  if (values.zoom?.kind === "keyword") setKeyword("zoom", "zoom");
  const unknownVisibility = unresolved.some((issue) => issue.property === "visibility");
  if (!unknownVisibility) setKeyword("visibility", "visibility");
  if (values.tabSize?.kind === "number")
    style.setProperty("tab-size", String(values.tabSize.value));
  else setLength("tab-size", "tabSize");

  if (values.fontFamily?.kind === "keyword") style.fontFamily = String(values.fontFamily.value);
  setLength("font-size", "fontSize");
  setNumber("font-weight", "fontWeight");
  setKeyword("font-style", "fontStyle");
  const lineHeight = values.lineHeight;
  const lineSpacing = values.lineSpacing;
  delete element.dataset.duiLineSpacing;
  if (lineSpacing) {
    const spacing = scalarCss(lineSpacing, input);
    if (spacing) {
      const base =
        lineHeight?.kind === "number"
          ? `${lineHeight.value}em`
          : (scalarCss(lineHeight, input) ?? "1em");
      style.lineHeight = `calc(${base} + ${spacing})`;
      if (input.spacingBetweenLines) applyLineSpacing(element, base, spacing);
    }
  } else if (lineHeight?.kind === "number") {
    style.lineHeight = String(lineHeight.value);
  } else {
    setLength("line-height", "lineHeight");
  }
  setLength("letter-spacing", "letterSpacing");
  setLength("word-spacing", "wordSpacing");
  setKeyword("text-align", "textAlign");
  setKeyword("text-decoration-line", "textDecorationLine");
  setColor("text-decoration-color", "textDecorationColor");
  setKeyword("text-decoration-style", "textDecorationStyle");
  setLength("text-decoration-thickness", "textDecorationThickness");
  setLength("text-underline-offset", "textUnderlineOffset");
  setKeyword("text-underline-position", "textUnderlinePosition");
  setKeyword("text-decoration-skip-ink", "textDecorationSkipInk");
  setKeyword("border-collapse", "borderCollapse");
  // `grow` is laid out automatically, and `growTableColumns` shares the room left over.
  const growing = keywordCss(values.tableLayout) === "grow";
  if (growing && element instanceof HTMLTableElement) {
    element.dataset.duiTableGrow = "";
    style.tableLayout = "auto";
  } else {
    delete element.dataset.duiTableGrow;
    if (growing)
      unresolved.push({
        property: "tableLayout",
        text: "tableLayout: grow",
        reason: "only the columns of a table element grow",
      });
    else setKeyword("table-layout", "tableLayout");
  }
  const borderSpacing = borderSpacingCss(values.borderSpacing, input);
  if (borderSpacing) style.setProperty("border-spacing", borderSpacing);
  const verticalAlign = keywordCss(values.verticalAlign);
  if (verticalAlign === "baseline-middle")
    style.setProperty("vertical-align", "-webkit-baseline-middle");
  else if (verticalAlign === "text-middle" || verticalAlign === "line-middle")
    applyMiddleAlign(element, verticalAlign, values, unresolved);
  else setKeyword("vertical-align", "verticalAlign");
  setKeyword("text-transform", "textTransform");
  setKeyword("overflow-wrap", "overflowWrap");
  setKeyword("text-overflow", "inlineTruncation");
  setKeyword("white-space", "whiteSpace");
  setKeyword("word-break", "wordBreak");
  setLength("text-indent", "textIndent");
  if (values.lineBreakStrategy?.kind === "keyword") {
    // The model's `greedy` is the initial `auto` behavior. It emits explicitly
    // because `text-wrap-style` is inherited: an element whose winner is greedy
    // must reset a balance/pretty value it would otherwise inherit.
    const strategy = String(values.lineBreakStrategy.value);
    style.setProperty("text-wrap-style", strategy === "greedy" ? "auto" : strategy);
  }
  if (values.fieldSizing?.kind === "keyword") {
    style.setProperty("field-sizing", String(values.fieldSizing.value));
  }

  // The union shaping maps (CSS Fonts 4 §6–7) are the authoritative variation and
  // feature input when present; the fontOpticalSize path below serves models that
  // carry optical sizing only as a length concept.
  const axes = values.fontVariationAxes;
  const axisList =
    axes?.kind === "fontVariationAxes" && Array.isArray(axes.axes)
      ? (axes.axes as { tag?: unknown; value?: unknown }[]).filter(
          (axis) =>
            typeof axis?.tag === "string" &&
            axis.tag.length === 4 &&
            typeof axis?.value === "number" &&
            Number.isFinite(axis.value),
        )
      : null;
  if (axisList) {
    if (axisList.length) {
      style.fontVariationSettings = axisList
        .map((axis) => `"${axis.tag}" ${axis.value}`)
        .join(", ");
    }
    if (!axisList.some((axis) => axis.tag === "opsz")) {
      // Without an opsz entry the model proves optical sizing off; the browser
      // default would otherwise instantiate opsz at the font size on its own.
      style.fontOpticalSizing = "none";
    }
  }
  const features = values.fontFeatures;
  if (features?.kind === "fontFeatures" && Array.isArray(features.settings)) {
    const list = (features.settings as { tag?: unknown; value?: unknown }[]).filter(
      (setting) =>
        typeof setting?.tag === "string" &&
        setting.tag.length === 4 &&
        typeof setting?.value === "number" &&
        Number.isFinite(setting.value),
    );
    if (list.length) {
      style.fontFeatureSettings = list
        .map((setting) => `"${setting.tag}" ${setting.value}`)
        .join(", ");
    }
  }

  const optical = values.fontOpticalSize;
  if (optical && !axisList) {
    if (keywordCss(optical) === "auto") {
      style.fontOpticalSizing = "auto";
    } else if (optical.kind === "length" || optical.kind === "clamp") {
      const size = ownLengthPx(optical, input, element);
      if (size === undefined)
        unresolved.push({
          property: "fontOpticalSize",
          text: `fontOpticalSize: ${scalarCss(optical, input)}`,
          reason: "the browser does not resolve the length on the element",
        });
      else {
        style.fontOpticalSizing = "none";
        style.fontVariationSettings = `"opsz" ${size}`;
      }
    }
  }

  const blur = scalarCss(values.backdropBlur, input);
  if (blur) write("backdrop-filter", `blur(${blur})`, "backdropBlur");
  setKeyword("position", "position");
  for (const [cssProperty, property] of [
    ["top", "top"],
    ["right", "right"],
    ["bottom", "bottom"],
    ["left", "left"],
  ]) {
    const keyword = keywordCss(values[property]);
    const css = keyword ?? scalarCss(values[property], input);
    if (css !== undefined) style.setProperty(cssProperty, css);
  }
  if (values.zIndex?.kind === "number") style.zIndex = String(values.zIndex.value);
  else setKeyword("z-index", "zIndex");

  const radius = scalarCss(values.borderRadius, input);
  if (radius) style.borderRadius = radius;
  for (const corner of ["TopLeft", "TopRight", "BottomRight", "BottomLeft"]) {
    const horizontal = values[`border${corner}Radius`];
    const vertical = values[`border${corner}RadiusY`];
    if (!horizontal && !vertical) continue;
    // A corner without a radius of its own has that of the box in this direction.
    const own = horizontal ?? values.borderRadius ?? { kind: "length", value: 0, unit: "px" };
    const radii = [own, vertical]
      .filter((value) => value && keywordCss(value) !== "auto")
      .map((value) => scalarCss(value, input));
    const name = corner.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
    if (radii.every((radius) => radius !== undefined))
      style.setProperty(`border${name}-radius`, radii.join(" "));
  }
  const borderWidth = scalarCss(values.borderWidth, input);
  if (borderWidth) style.borderWidth = borderWidth;
  setLength("border-top-width", "borderTopWidth");
  setLength("border-right-width", "borderRightWidth");
  setLength("border-bottom-width", "borderBottomWidth");
  setLength("border-left-width", "borderLeftWidth");
  setKeyword("border-style", "borderStyle");
  setKeyword("border-top-style", "borderTopStyle");
  setKeyword("border-right-style", "borderRightStyle");
  setKeyword("border-bottom-style", "borderBottomStyle");
  setKeyword("border-left-style", "borderLeftStyle");
  setColor("border-top-color", "borderTopColor");
  setColor("border-right-color", "borderRightColor");
  setColor("border-bottom-color", "borderBottomColor");
  setColor("border-left-color", "borderLeftColor");

  const outline = scalarCss(values.outline, input);
  if (outline) style.setProperty("outline", outline);
  setLength("outline-width", "outlineWidth");
  setKeyword("outline-style", "outlineStyle");
  setColor("outline-color", "outlineColor");
  setKeyword("outline-color", "outlineColor");
  setLength("outline-offset", "outlineOffset");

  if (values.fillLayers) applyFillLayers(style, values.fillLayers, input);
  setKeyword("background-clip", "backgroundClip");

  const dotRadius = values.dotRadius ?? {
    kind: "length",
    value: 1,
    unit: "px",
  };
  const dotColor = values.dotColor ?? { kind: "color", value: "#000000" };
  const tileWidth = values.tileWidth ?? {
    kind: "length",
    value: 8,
    unit: "px",
  };
  const tileHeight = values.tileHeight ?? {
    kind: "length",
    value: 8,
    unit: "px",
  };
  if (
    !values.fillLayers &&
    (values.dotRadius || values.dotColor || values.tileWidth || values.tileHeight)
  ) {
    const radiusCss = scalarCss(dotRadius, input) ?? "1px";
    const colorCss = scalarCss(dotColor, input) ?? "#000000";
    style.backgroundImage = `radial-gradient(circle at center, ${colorCss} 0, ${colorCss} ${radiusCss}, transparent ${radiusCss}, transparent 100%)`;
    style.backgroundSize = `${scalarCss(tileWidth, input) ?? "8px"} ${scalarCss(tileHeight, input) ?? "8px"}`;
  }

  if (values.boxShadow?.kind === "keyword") {
    style.boxShadow = String(values.boxShadow.value);
  } else if (
    values.shadowX ||
    values.shadowY ||
    values.shadowBlur ||
    values.shadowSpread ||
    values.shadowColor
  ) {
    const part = (value: Json | undefined, fallback: string) => scalarCss(value, input) ?? fallback;
    const shadow = `${part(values.shadowX, "0px")} ${part(values.shadowY, "0px")} ${part(values.shadowBlur, "0px")} ${part(values.shadowSpread, "0px")} ${part(values.shadowColor, "#000000")}`;
    // CSS box-shadow lengths take no percentage: the shadow is reported, named by its lengths
    // in percent.
    const percent = ["shadowX", "shadowY", "shadowBlur", "shadowSpread"].filter(
      (property) => values[property]?.kind === "length" && values[property]?.unit === "percent",
    );
    write("box-shadow", shadow, percent[0] ?? "shadowBlur");
    for (const property of percent.slice(1))
      unresolved.push({
        property,
        text: `box-shadow: ${shadow}`,
        reason: "this browser has no such box-shadow value",
      });
  }
  // The elevation's shadows lie under the box's own.
  const light = keywordCss(values.elevationLight) ?? "levels";
  const raised = elevationCss(
    light === "levels" ? values.elevation : undefined,
    scalarCss(values.elevationSpotColor, input) ?? "#000000",
    scalarCss(values.elevationAmbientColor, input) ?? "#000000",
  );
  const own = style.boxShadow && style.boxShadow !== "none" ? `${style.boxShadow}, ` : "";
  if (raised) style.boxShadow = `${own}${raised}`;
  else if (values.elevation && !isSurfaceElevation(values.elevation))
    unresolved.push({
      property: "elevation",
      text: `elevation: ${scalarCss(values.elevation, input) ?? values.elevation.kind}`,
      reason:
        light === "levels"
          ? "only the published Material levels in px or dp are drawn"
          : `CSS has no shadow of a light source (elevationLight: ${light})`,
    });

  setKeyword("direction", "writingDirection");
  setKeyword("writing-mode", "writingMode");
  setKeyword("color-scheme", "colorScheme");
  setKeyword("appearance", "appearance");
  setKeyword("container-type", "containerType");
  setKeyword("box-sizing", "boxSizing");
  const flow = keywordCss(values.gridAutoFlow);
  if (flow === "row" || flow === "column") style.gridAutoFlow = flow;
  markLaneGrid(element, values, unresolved);
  for (const property of [
    "gridTemplateColumns",
    "gridTemplateRows",
    "gridAutoColumns",
    "gridAutoRows",
  ] as const) {
    const value = values[property];
    if (value?.kind === "tracks" && value.tracks.length) {
      style[property] = value.tracks
        .map((track: Json | string) => trackCss(track, input))
        .join(" ");
    }
  }
  const gridAreas = gridAreasCss(values.gridTemplateAreas);
  if (gridAreas) style.gridTemplateAreas = gridAreas;
  for (const [cssProperty, property] of [
    ["grid-column-start", "gridColumnStart"],
    ["grid-row-start", "gridRowStart"],
  ]) {
    const value = values[property];
    const line = gridLineCss(value);
    if (line) style.setProperty(cssProperty, line);
    else setKeyword(cssProperty, property);
  }
  for (const [cssProperty, property] of [
    ["grid-column-end", "gridColumnEnd"],
    ["grid-row-end", "gridRowEnd"],
  ]) {
    const value = values[property];
    const line = gridLineCss(value);
    if (line) style.setProperty(cssProperty, line);
    else setKeyword(cssProperty, property);
  }
  for (const axis of [
    { start: "gridColumnStart", end: "gridColumnEnd", span: "gridColumnSpan" },
    { start: "gridRowStart", end: "gridRowEnd", span: "gridRowSpan" },
  ]) {
    const span = values[axis.span];
    if (span?.kind !== "number") continue;
    const startLine = isDefiniteGridLine(values[axis.start]);
    const endLine = isDefiniteGridLine(values[axis.end]);
    const startPresent = values[axis.start] !== undefined;
    const endPresent = values[axis.end] !== undefined;
    if (axis.span === "gridColumnSpan") {
      if (endLine && !startLine && !startPresent) style.gridColumnStart = `span ${span.value}`;
      else if (!endLine && !endPresent) style.gridColumnEnd = `span ${span.value}`;
    } else {
      if (endLine && !startLine && !startPresent) style.gridRowStart = `span ${span.value}`;
      else if (!endLine && !endPresent) style.gridRowEnd = `span ${span.value}`;
    }
  }

  const transform = transformCss(values.transform, input);
  const unknownOrigin = unresolved.some(
    (issue) => issue.property === "transformOriginX" || issue.property === "transformOriginY",
  );
  const x = values.transformOriginX ? scalarCss(values.transformOriginX, input) : "center";
  const y = values.transformOriginY ? scalarCss(values.transformOriginY, input) : "center";
  // CSS's center initial is valid only when that axis is absent. An unresolved
  // axis must not silently acquire it, because a center origin is a concrete guess.
  // Nor may the transform itself paint around the host's center default.
  const originIsKnown = !unknownOrigin && x !== undefined && y !== undefined;
  if (transform && originIsKnown) {
    style.transform = transform;
    // The model's transform already composes the independent `translate`, `rotate`, and
    // `scale` properties, so a page sheet must not apply them a second time.
    style.translate = "none";
    style.rotate = "none";
    style.scale = "none";
  }
  // A depth alone also needs the declaration, with the planar axes at their center initial.
  if (
    (values.transformOriginX || values.transformOriginY || values.transformOriginZ) &&
    originIsKnown
  ) {
    const z = scalarCss(values.transformOriginZ, input);
    style.transformOrigin = z ? `${x} ${y} ${z}` : `${x} ${y}`;
  }
  const columnCount = numericStyleNumber(values.columnCount);
  const columnWidth = multicolLengthCss(values.columnWidth, input);
  if (columnCount !== undefined) element.dataset.duiMulticolCount = String(columnCount);
  else delete element.dataset.duiMulticolCount;
  if (columnWidth !== undefined) element.dataset.duiMulticolWidth = String(columnWidth);
  else delete element.dataset.duiMulticolWidth;
  const columnGap = multicolLengthCss(values.columnGap ?? values.gap, input);
  if (columnGap !== undefined) element.dataset.duiMulticolGap = String(columnGap);
  else delete element.dataset.duiMulticolGap;
  const columnFill = keywordCss(values.columnFill);
  if (columnFill) element.dataset.duiMulticolFill = columnFill;
  else delete element.dataset.duiMulticolFill;
  const breakInside = keywordCss(values.breakInside);
  if (breakInside) element.dataset.duiBreakInside = breakInside;
  else delete element.dataset.duiBreakInside;
  const columnSpan = keywordCss(values.columnSpan);
  if (columnSpan) element.dataset.duiColumnSpan = columnSpan;
  else delete element.dataset.duiColumnSpan;
  if (input.nativeColumns) {
    setNumber("column-count", "columnCount");
    setKeyword("column-count", "columnCount");
    if (columnWidth !== undefined) style.columnWidth = columnWidth;
    setKeyword("column-width", "columnWidth");
    setKeyword("column-fill", "columnFill");
    setKeyword("break-inside", "breakInside");
    setKeyword("column-span", "columnSpan");
  }
  setKeyword("isolation", "isolation");
  for (const declaration of simpleCss(values, (value) => scalarCss(value, input))) {
    const { property, css, value } = declaration;
    if (value !== undefined && CSS.supports(css, value)) style.setProperty(css, value);
    else
      unresolved.push({
        property,
        text: `${css}: ${value ?? JSON.stringify(values[property]?.value)}`,
        reason: `this browser has no such ${css} value`,
      });
  }
  nativeText(element, values, (value) => scalarCss(value, input), unresolved);
  lineStrut(element, values, (value) => ownLengthPx(value, input, element), unresolved);
  nativeBox(element, values, unresolved);
  edgeCutout(element, values, unresolved);
  applyMaskLayers(style, values.maskLayers, input, unresolved);
  applyBorderImage(style, values.borderImage, input, unresolved);
  applyMaskBorder(style, values.maskBorder, input, unresolved);
  applyReflection(style, values.reflection, input, unresolved);
  applyOffsetPath(style, values, input, unresolved);
  applyVectorViewBox(element, values.vectorViewBox, unresolved);
  const filter = filterCss(values.filter, input, unresolved);
  if (filter) style.filter = filter;
  if (values.clipShape) applyClipShape(style, values.clipShape, input, unresolved);
  if (values.wrapShape) applyWrapShape(style, values.wrapShape, input, unresolved);
  if (values.imageCrop) applyImageCrop(style, values.imageCrop, input, unresolved);
  if (values.boxShape) applyBoxShape(style, values.boxShape, input, unresolved);
  applyImageSlice(element, values, input, unresolved);
  // The containing block of the `foregroundLayers` overlay, when the box has one.
  if (
    (!style.position || style.position === "static") &&
    element.querySelector(":scope > [data-dui-foreground]")
  )
    style.position = "relative";
  applyVectorPaint(style, values, input, unresolved);
  markStrokeApart(element, values, input, unresolved);
  applyPathTrim(element, values, unresolved);
  applyLineClamp(element, values, unresolved);
  applyListMarker(element, marker, input, unresolved);
}

/**
 * Android `PlaceholderSpan` alignments of a box without lines of its own, whose baseline is
 * its bottom edge, from the parent's font and line height as the browser lays them out.
 * `text-middle` raises the box's middle by half the difference of the font's rounded ascent
 * and descent; `line-middle` puts it in the middle of a line as high as the line height, so
 * only a box no higher than that, with no margin of its own, is drawn.
 */
function applyMiddleAlign(
  element: HTMLElement,
  align: string,
  values: StyleValues,
  unresolved: UnresolvedIssue[],
): void {
  const report = (reason: string): void => {
    unresolved.push({ property: "verticalAlign", text: align, reason });
  };
  const height = values.height;
  const parent = element.parentElement;
  if (height?.kind !== "length" || height.unit !== "px" || !parent || element.textContent?.trim())
    return report("only a box of a pixel height without text of its own is aligned");
  const box = Number(height.value);
  const font = getComputedStyle(parent);
  if (align === "text-middle") {
    const context = document.createElement("canvas").getContext("2d");
    if (!context) return report("the font's ascent and descent cannot be measured");
    context.font = `${font.fontStyle} ${font.fontWeight} ${font.fontSize} ${font.fontFamily}`;
    const metrics = context.measureText("x");
    const middle =
      (Math.round(metrics.fontBoundingBoxAscent) - Math.round(metrics.fontBoundingBoxDescent)) / 2;
    element.style.verticalAlign = `${middle - box / 2}px`;
    return;
  }
  const line = font.lineHeight.endsWith("px") ? Number.parseFloat(font.lineHeight) : Number.NaN;
  if (!(line >= box) || values.marginTop)
    return report(
      "only a box no higher than a pixel line height, without a top margin, is aligned",
    );
  element.style.verticalAlign = "top";
  element.style.marginTop = `${(line - box) / 2}px`;
}

/**
 * `gridAutoFlow: row-lanes` and `column-lanes`: the grid is laid out with `row` or `column`
 * flow, its items keep their own length along the lanes, and `stackLaneGrids` stacks them.
 */
function markLaneGrid(element: HTMLElement, values: StyleValues, unresolved: UnresolvedIssue[]) {
  const flow = keywordCss(values.gridAutoFlow);
  const display = keywordCss(values.display);
  const lanes =
    (flow === "row-lanes" || flow === "column-lanes") &&
    (display === "grid" || display === "inline-grid");
  if (!lanes) {
    delete element.dataset.duiLanes;
    return;
  }
  const down = flow === "row-lanes";
  const content = keywordCss(down ? values.justifyContent : values.alignContent);
  const writing = keywordCss(values.writingMode);
  if (
    (content !== undefined && !["normal", "start", "stretch", "flex-start"].includes(content)) ||
    (writing !== undefined && writing !== "horizontal-tb")
  ) {
    delete element.dataset.duiLanes;
    unresolved.push({
      property: "gridAutoFlow",
      text: `gridAutoFlow: ${flow}`,
      reason: "only lanes from the start of a horizontal grid are stacked",
    });
    return;
  }
  element.style.gridAutoFlow = down ? "row" : "column";
  element.dataset.duiLanes = down ? "down" : "along";
}

/**
 * Draw `maxLines` with the browser's legacy clamp (CSS Overflow 4 §webkit-line-clamp):
 * the reference engine has no standard `line-clamp`, and a vertical `-webkit-box` computes
 * to `flow-root` (`-webkit-inline-box` to `inline-block`), which is exactly the block
 * line-clamp container of the model. That clamp always draws an ellipsis, so without one the
 * box gets the height of its lines instead. A display neither can keep is reported.
 */
function applyLineClamp(
  element: HTMLElement,
  values: StyleValues,
  unresolved: UnresolvedIssue[],
): void {
  const { style } = element;
  const value = values.maxLines;
  if (value?.kind !== "number") return;
  const lines = Number(value.value);
  const display = keywordCss(values.display);
  // `max-lines` applies to block containers only.
  if (display && !["block", "flow-root", "inline-block", "list-item"].includes(display)) return;
  const unsupported = (reason: string) =>
    unresolved.push({
      property: "maxLines",
      text: `maxLines: ${lines}`,
      reason,
    });
  if (display === undefined || display === "list-item") {
    unsupported("render-web draws maxLines only on a declared block or inline-block display");
    return;
  }
  const overflowY = keywordCss(values.overflowY);
  if (overflowY !== "hidden" && overflowY !== "clip") style.overflowY = "clip";
  if (keywordCss(values.blockEllipsis) !== "ellipsis") {
    const computed = getComputedStyle(element);
    const edges = [
      computed.paddingTop,
      computed.paddingBottom,
      computed.borderTopWidth,
      computed.borderBottomWidth,
    ];
    const outside = computed.boxSizing === "border-box" ? edges.map((edge) => ` + ${edge}`) : [];
    const height = `calc(${lines} * 1lh${outside.join("")})`;
    const own = computed.maxHeight;
    style.maxHeight = own === "none" ? height : `min(${own}, ${height})`;
    return;
  }
  style.display = display === "inline-block" ? "-webkit-inline-box" : "-webkit-box";
  style.setProperty("-webkit-box-orient", "vertical");
  style.setProperty("-webkit-line-clamp", String(lines));
}

function placeholder(reason: string, locationText: string, subject = "placeholder"): HTMLElement {
  const element = document.createElement("div");
  element.className = "dui-placeholder";
  element.dataset.location = locationText;
  element.title = reason;
  element.setAttribute("role", "note");
  element.setAttribute("aria-label", `Unknown placeholder: ${subject}`);
  element.setAttribute("aria-description", reason);

  const content = document.createElement("span");
  content.className = "dui-placeholder-content";
  content.setAttribute("aria-hidden", "true");
  const glyph = document.createElement("span");
  glyph.className = "dui-placeholder-glyph";
  glyph.textContent = "?";
  const label = document.createElement("span");
  label.className = "dui-placeholder-subject";
  label.textContent = subject;
  content.append(glyph, label);
  element.append(content);
  return element;
}

const SVG_NAMESPACE = "http://www.w3.org/2000/svg";
const SVG_HTML_INTEGRATION_POINTS = new Set(["foreignObject", "desc", "title"]);
// MathML Core §2.1: the contents of these token elements are HTML again, as the HTML parser
// builds them (HTML §13.2.6.5, MathML text integration points).
const MATHML_NAMESPACE = "http://www.w3.org/1998/Math/MathML";
const MATHML_TEXT_INTEGRATION_POINTS = new Set(["mi", "mo", "mn", "ms", "mtext"]);
type NamespaceContext = "html" | "svg" | "math";

const SVG_ATTRIBUTE_NAMES: Record<string, string> = {
  accentHeight: "accent-height",
  alignmentBaseline: "alignment-baseline",
  arabicForm: "arabic-form",
  baselineShift: "baseline-shift",
  capHeight: "cap-height",
  clipPath: "clip-path",
  clipRule: "clip-rule",
  colorInterpolation: "color-interpolation",
  colorInterpolationFilters: "color-interpolation-filters",
  colorProfile: "color-profile",
  colorRendering: "color-rendering",
  dominantBaseline: "dominant-baseline",
  enableBackground: "enable-background",
  fillOpacity: "fill-opacity",
  fillRule: "fill-rule",
  floodColor: "flood-color",
  floodOpacity: "flood-opacity",
  fontFamily: "font-family",
  fontSize: "font-size",
  fontSizeAdjust: "font-size-adjust",
  fontStretch: "font-stretch",
  fontStyle: "font-style",
  fontVariant: "font-variant",
  fontWeight: "font-weight",
  glyphName: "glyph-name",
  glyphOrientationHorizontal: "glyph-orientation-horizontal",
  glyphOrientationVertical: "glyph-orientation-vertical",
  horizAdvX: "horiz-adv-x",
  horizOriginX: "horiz-origin-x",
  imageRendering: "image-rendering",
  letterSpacing: "letter-spacing",
  lightingColor: "lighting-color",
  markerEnd: "marker-end",
  markerMid: "marker-mid",
  markerStart: "marker-start",
  maskType: "mask-type",
  overlinePosition: "overline-position",
  overlineThickness: "overline-thickness",
  paintOrder: "paint-order",
  pointerEvents: "pointer-events",
  renderingIntent: "rendering-intent",
  shapeRendering: "shape-rendering",
  stopColor: "stop-color",
  stopOpacity: "stop-opacity",
  strikethroughPosition: "strikethrough-position",
  strikethroughThickness: "strikethrough-thickness",
  strokeDasharray: "stroke-dasharray",
  strokeDashoffset: "stroke-dashoffset",
  strokeLinecap: "stroke-linecap",
  strokeLinejoin: "stroke-linejoin",
  strokeMiterlimit: "stroke-miterlimit",
  strokeOpacity: "stroke-opacity",
  strokeWidth: "stroke-width",
  textAnchor: "text-anchor",
  textDecoration: "text-decoration",
  textRendering: "text-rendering",
  transformOrigin: "transform-origin",
  underlinePosition: "underline-position",
  underlineThickness: "underline-thickness",
  unicodeBidi: "unicode-bidi",
  unicodeRange: "unicode-range",
  unitsPerEm: "units-per-em",
  vAlphabetic: "v-alphabetic",
  vHanging: "v-hanging",
  vIdeographic: "v-ideographic",
  vMathematical: "v-mathematical",
  vectorEffect: "vector-effect",
  vertAdvY: "vert-adv-y",
  vertOriginX: "vert-origin-x",
  vertOriginY: "vert-origin-y",
  wordSpacing: "word-spacing",
  writingMode: "writing-mode",
  xHeight: "x-height",
};

function createElementForTag(tag: string, parentNamespace: NamespaceContext): HTMLElement {
  if (parentNamespace === "svg" || tag === "svg") {
    return document.createElementNS(SVG_NAMESPACE, tag) as unknown as HTMLElement;
  }
  if (parentNamespace === "math" || tag === "math") {
    return document.createElementNS(MATHML_NAMESPACE, tag) as unknown as HTMLElement;
  }
  return document.createElement(tag);
}

function childNamespaceContext(element: HTMLElement): NamespaceContext {
  if (element.namespaceURI === MATHML_NAMESPACE)
    return MATHML_TEXT_INTEGRATION_POINTS.has(element.localName) ? "html" : "math";
  if (element.namespaceURI !== SVG_NAMESPACE) return "html";
  return SVG_HTML_INTEGRATION_POINTS.has(element.localName) ? "html" : "svg";
}

function domAttributeName(element: HTMLElement, name: string): string {
  if (name === "className") return "class";
  if (name === "htmlFor") return "for";
  if (element instanceof SVGElement) return SVG_ATTRIBUTE_NAMES[name] ?? name;
  return name;
}

function roleTag(node: Json, parentNamespace: NamespaceContext): string {
  const role = node.role;
  if (role === "container") return "div";
  if (role === "text") return "span";
  if (role === "image") return "img";
  if (role === "button") return "button";
  if (role === "textField") return "input";
  if (role === "list") return "ul";
  if (role === "listItem") return "li";
  if (role === "scroll") return "div";
  if (role === "link") return "a";
  if (typeof node.module === "string" && node.module)
    return parentNamespace === "svg" ? "g" : "span";
  const tag = String(node.tag ?? "div");
  if (tag === "dui:before" || tag === "dui:after") return "span";
  return /^[A-Za-z][A-Za-z0-9._-]*$/.test(tag) ? tag : "div";
}

function propExpressionProblems(node: Json): UnresolvedIssue[] {
  const issues: UnresolvedIssue[] = [];
  for (const [name, expression] of Object.entries(node.props ?? {})) {
    if (
      name.startsWith("on") ||
      name === "assetSrc" ||
      name === "intrinsicWidth" ||
      name === "intrinsicHeight" ||
      name === "style"
    )
      continue;
    const problem = expressionProblem(expression as Json);
    if (problem) {
      issues.push({
        property: name,
        text: problem.text,
        reason: problem.reason,
      });
    }
  }
  return issues;
}

function elementUnresolvedIssues(node: Json, styleIssues: UnresolvedIssue[]): UnresolvedIssue[] {
  return [...styleIssues, ...propExpressionProblems(node)];
}

const REACT_UNITLESS_STYLE_PROPERTIES = new Set([
  "animationIterationCount",
  "aspectRatio",
  "borderImageOutset",
  "borderImageSlice",
  "borderImageWidth",
  "boxFlex",
  "boxFlexGroup",
  "boxOrdinalGroup",
  "columnCount",
  "columns",
  "flex",
  "flexGrow",
  "flexPositive",
  "flexShrink",
  "flexNegative",
  "flexOrder",
  "fontWeight",
  "gridArea",
  "gridColumn",
  "gridColumnEnd",
  "gridColumnSpan",
  "gridColumnStart",
  "gridRow",
  "gridRowEnd",
  "gridRowSpan",
  "gridRowStart",
  "lineClamp",
  "lineHeight",
  "opacity",
  "order",
  "orphans",
  "scale",
  "tabSize",
  "widows",
  "zIndex",
  "zoom",
  "fillOpacity",
  "floodOpacity",
  "stopOpacity",
  "strokeDasharray",
  "strokeDashoffset",
  "strokeMiterlimit",
  "strokeOpacity",
  "strokeWidth",
]);

function reactStylePropertyName(name: string): string {
  if (name.startsWith("--")) return name;
  return name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
}

function evaluatedInlineStyle(node: Json, scope: RenderScope): [string, unknown][] {
  const expression = node.props?.style as Json | undefined;
  if (!expression || expressionProblem(expression)) return [];
  const value = evaluateExpr(expression, scope);
  if (!isObject(value) || Array.isArray(value)) return [];
  return Object.entries(value);
}

function inlineStyleCss(name: string, entry: unknown): string | undefined {
  if (entry === undefined || entry === null) return undefined;
  if (typeof entry === "number" && Number.isFinite(entry)) {
    return REACT_UNITLESS_STYLE_PROPERTIES.has(name) ? String(entry) : `${entry}px`;
  }
  if (typeof entry === "string") return entry;
  return undefined;
}

function inlinePositioningOverrides(
  node: Json,
  scope: RenderScope,
): { values: Map<string, string>; unknown: Map<string, UnresolvedIssue> } {
  const values = new Map<string, string>();
  const unknown = new Map<string, UnresolvedIssue>();
  for (const [name, entry] of evaluatedInlineStyle(node, scope)) {
    const css = inlineStyleCss(name, entry);
    if (css === undefined) continue;
    const cssProperty = reactStylePropertyName(name);
    const targets =
      cssProperty === "position"
        ? ["position"]
        : cssProperty === "inset"
          ? ["top", "right", "bottom", "left"]
          : POSITION_INSET_PROPERTIES.has(cssProperty)
            ? [cssProperty]
            : [];
    if (!targets.length || !CSS.supports(cssProperty, css)) continue;
    const uncertain = /\b(?:var|env)\(/.test(css);
    for (const property of targets) {
      if (uncertain) {
        values.delete(property);
        unknown.set(property, {
          property,
          text: `inline ${name}: ${css}`,
          reason: "inline positioning value depends on an unresolved CSS variable input",
        });
      } else {
        unknown.delete(property);
        values.set(property, css);
      }
    }
  }
  return { values, unknown };
}

const MODELED_LIST_MARKER_INLINE_PROPERTIES = new Set([
  "listStyle",
  "listStyleType",
  "listStylePosition",
  "listStyleImage",
]);
const MODEL_GATED_INLINE_STYLE_PROPERTIES = new Set(["object-fit", "object-position"]);

function applyInlineStyleProp(element: HTMLElement, node: Json, scope: RenderScope): void {
  for (const [name, entry] of evaluatedInlineStyle(node, scope)) {
    if (MODELED_LIST_MARKER_INLINE_PROPERTIES.has(name)) continue;
    const css = inlineStyleCss(name, entry);
    const property = reactStylePropertyName(name);
    // The inline style object is input to the same cascade the model already decided;
    // copying a vector paint entry raw would paint over or under the proven winner when
    // the model carries evidence for the property, and is the only paint fact when it
    // does not.
    if (
      css !== undefined &&
      VECTOR_PAINT_CSS_PROPERTIES.has(property.toLowerCase()) &&
      vectorPaintEvidence(node, property.toLowerCase())
    )
      continue;
    // The model renderer can withhold replaced-content fitting when the natural-size
    // proof is missing. Never let the source style object reapply what the model gate
    // deliberately withheld.
    if (css !== undefined && !MODEL_GATED_INLINE_STYLE_PROPERTIES.has(property))
      element.style.setProperty(property, css);
  }
}

function remoteCopyUrls(model: Json): Set<string> {
  const urls = new Set<string>();
  for (const entry of model.executedDocument?.remoteResources ?? []) {
    if (typeof entry?.url !== "string" || typeof entry?.asset !== "string") continue;
    try {
      const url = new URL(entry.url);
      url.hash = "";
      urls.add(url.href);
    } catch {
      // malformed provenance is ignored here; validation reports it
    }
  }
  return urls;
}

function recordedRemoteImageUrl(node: Json, scope: RenderScope): string | undefined {
  const source = evaluateExpr(node.props?.src as Json, scope);
  if (typeof source !== "string" || !source) return undefined;
  try {
    const url = new URL(source, window.location.href);
    url.hash = "";
    return scope.remoteResourceUrls?.has(url.href) ? url.href : undefined;
  } catch {
    return undefined;
  }
}

function applyProps(element: HTMLElement, node: Json, scope: RenderScope): void {
  for (const [name, expression] of Object.entries(node.props ?? {})) {
    if (
      // The bitmap size of a drawn canvas comes from its drawing; setting it again clears it.
      (node.tag === "canvas" &&
        /^(width|height|data-dui-canvas-frame)$/i.test(name) &&
        (node.drawing || node.props?.["data-dui-canvas-status"]?.value === "recorded")) ||
      name.startsWith("on") ||
      name === "assetSrc" ||
      name === "intrinsicWidth" ||
      name === "intrinsicHeight" ||
      ((name === "src" || name === "srcset") && (node.tag === "img" || node.role === "image"))
    )
      continue;
    if (expressionProblem(expression as Json)) continue;
    const value = evaluateExpr(expression as Json, scope);
    if (value === undefined || value === null) continue;
    const attributeName = domAttributeName(element, name);
    // Vector paint presentation attributes are author-level specificity-zero cascade
    // inputs, not paint facts. When the model carries evidence for the attribute's
    // property, the raw attribute must not survive here: it could paint a cascade loser
    // or an unproven value the model deliberately left unresolved. Without evidence the
    // attribute is the only paint fact and copies as before.
    if (
      element instanceof SVGElement &&
      VECTOR_PAINT_CSS_PROPERTIES.has(attributeName.toLowerCase()) &&
      vectorPaintEvidence(node, attributeName.toLowerCase())
    )
      continue;
    if (
      attributeName.toLowerCase() === "autofocus" ||
      /^data-dui-(before|after)$/i.test(attributeName) ||
      /^data-dui-scroll-(?:(?:max-)?(?:left|top)|status)$/i.test(attributeName)
    )
      continue;
    if (typeof value === "boolean") {
      if (value) element.setAttribute(attributeName, "");
      if (name === "disabled" && "disabled" in element)
        (element as HTMLButtonElement).disabled = value;
    } else if (typeof value === "string" || typeof value === "number") {
      element.setAttribute(attributeName, String(value));
      if (name === "value" && "value" in element)
        (element as HTMLInputElement).value = String(value);
    }
  }
  if (element instanceof HTMLImageElement) {
    const asset = evaluateExpr(node.props?.assetSrc as Json, scope);
    if (typeof asset === "string" && asset && scope.input.assetBaseUrl) {
      const url = new URL(asset, scope.input.assetBaseUrl).href;
      // `imageResolution` (image pixels per layout unit) is the density descriptor Chrome
      // sizes an image by: `srcset="a.png 2x"` gives it half the natural size. A `src` would
      // be another, 1x candidate, so the image then has only the `srcset`.
      const resolution = (node.style as Json[] | undefined)
        ?.filter((declaration) => declaration.property === "imageResolution")
        .at(-1)?.value;
      if (resolution?.kind === "number" && resolution.value > 0)
        element.srcset = `${url} ${resolution.value}x`;
      else element.src = url;
    } else {
      const remote = recordedRemoteImageUrl(node, scope);
      if (remote) element.src = remote;
    }
    // `intrinsicWidth` / `intrinsicHeight` describe the bytes, not the author's markup. They
    // are never written as `width` / `height` attributes: those are presentational size hints
    // (HTML "dimension attributes"), so an image the stylesheet stretches to `width: 100%`
    // would keep its natural pixel height instead of its aspect ratio. Loaded bytes give the
    // browser the same natural size; an image without bytes uses them for its placeholder.
    if (!element.getAttribute("alt")) element.alt = "";
  }
  if (element instanceof HTMLAnchorElement && !element.getAttribute("href")) element.href = "#";
}

function positiveLengthValue(value: unknown): number | undefined {
  const number =
    typeof value === "number" ? value : typeof value === "string" ? Number(value) : NaN;
  return Number.isFinite(number) && number > 0 ? number : undefined;
}

function imageFallbackDimensions(
  node: Json,
  scope: RenderScope,
): { width: number; height: number } | undefined {
  const intrinsicWidth = positiveLengthValue(
    evaluateExpr(node.props?.intrinsicWidth as Json, scope),
  );
  const intrinsicHeight = positiveLengthValue(
    evaluateExpr(node.props?.intrinsicHeight as Json, scope),
  );
  const attributeWidth = positiveLengthValue(evaluateExpr(node.props?.width as Json, scope));
  const attributeHeight = positiveLengthValue(evaluateExpr(node.props?.height as Json, scope));
  if (attributeWidth && attributeHeight) return { width: attributeWidth, height: attributeHeight };
  if (!intrinsicWidth || !intrinsicHeight) return undefined;
  if (attributeWidth)
    return {
      width: attributeWidth,
      height: (attributeWidth * intrinsicHeight) / intrinsicWidth,
    };
  if (attributeHeight)
    return {
      width: (attributeHeight * intrinsicWidth) / intrinsicHeight,
      height: attributeHeight,
    };
  return { width: intrinsicWidth, height: intrinsicHeight };
}

const CANVAS_UNRENDERABLE_REASON = "canvas drawing not rasterized";

// An executed `<canvas>` whose drawing dui does not rasterize carries
// `data-dui-canvas-status="unrenderable"`. It is drawn as a labelled placeholder of the
// canvas's own box: cascade styles first, then the size proven by dui-layout, then the
// HTML width/height attributes (default 300x150). Pixels are never guessed.
function unrenderableCanvasReason(node: Json, scope: RenderScope): string | undefined {
  if (node.tag !== "canvas") return undefined;
  if (evaluateExpr(node.props?.["data-dui-canvas-status"] as Json, scope) !== "unrenderable")
    return undefined;
  const reason = evaluateExpr(node.props?.["data-dui-canvas-reason"] as Json, scope);
  return typeof reason === "string" && reason ? reason : CANVAS_UNRENDERABLE_REASON;
}

function canvasFallbackDimensions(
  node: Json,
  scope: RenderScope,
): { width: number; height: number } {
  const laidOutWidth = positiveLengthValue(
    evaluateExpr(node.props?.["data-dui-canvas-width"] as Json, scope),
  );
  const laidOutHeight = positiveLengthValue(
    evaluateExpr(node.props?.["data-dui-canvas-height"] as Json, scope),
  );
  if (laidOutWidth && laidOutHeight) return { width: laidOutWidth, height: laidOutHeight };
  const attributeWidth = nonNegativeIntegerAttribute(
    evaluateExpr(node.props?.width as Json, scope),
  );
  const attributeHeight = nonNegativeIntegerAttribute(
    evaluateExpr(node.props?.height as Json, scope),
  );
  return { width: attributeWidth ?? 300, height: attributeHeight ?? 150 };
}

function nonNegativeIntegerAttribute(value: unknown): number | undefined {
  const number =
    typeof value === "number" ? value : typeof value === "string" ? Number(value.trim()) : NaN;
  return Number.isInteger(number) && number >= 0 ? number : undefined;
}

function applyImageFallbackDimensions(entry: RenderedElement, values: StyleValues): void {
  const { element, node } = entry;
  if (!element.classList.contains("dui-placeholder")) return;
  // A missing asset can still have a known zero axis. Only remove the diagnostic's
  // own minimum and decoration. Unknown replaced sizes can also serialize as 0px.
  if (node.tag === "img" || node.role === "image") {
    for (const axis of ["width", "height"] as const) {
      const size = values[axis];
      element.classList.toggle(
        `dui-zero-image-${axis}`,
        size?.kind === "length" && size.value === 0 && Number.parseFloat(element.style[axis]) === 0,
      );
    }
  }
  if (entry.imageFallbackWidth === undefined || entry.imageFallbackHeight === undefined) return;
  if (!entry.element.style.aspectRatio)
    entry.element.style.aspectRatio = `${entry.imageFallbackWidth} / ${entry.imageFallbackHeight}`;
  if (!entry.element.style.width && !entry.element.style.height) {
    entry.element.style.width = `${entry.imageFallbackWidth}px`;
    entry.element.style.height = `${entry.imageFallbackHeight}px`;
  }
}

function copyImageLayoutToPlaceholder(image: HTMLImageElement, replacement: HTMLElement): void {
  for (const className of image.classList) replacement.classList.add(className);
  if (image.dataset.duiNode) replacement.dataset.duiNode = image.dataset.duiNode;
  if (image.dataset.duiUnresolved) replacement.dataset.duiUnresolved = image.dataset.duiUnresolved;
}

function observedControlProp(node: Json, scope: RenderScope, name: string): string | undefined {
  const value = evaluateExpr(node.props?.[`data-dui-control-${name}`] as Json, scope);
  return typeof value === "string" ? value : undefined;
}

// An executed model carries the settled IDL state of form controls as `data-dui-control-*`
// facts (value, checkedness, indeterminate, selectedness). Chrome paints that live state, not
// the content attributes, so the renderer sets the same IDL properties. It runs after the
// children are appended: a textarea's child text and a select's options must exist first.
function applyObservedControlState(element: HTMLElement, node: Json, scope: RenderScope): void {
  const value = observedControlProp(node, scope, "value");
  if (
    value !== undefined &&
    (element instanceof HTMLInputElement || element instanceof HTMLTextAreaElement)
  )
    element.value = value;
  if (element instanceof HTMLInputElement) {
    const checked = observedControlProp(node, scope, "checked");
    if (checked !== undefined) element.checked = checked === "true";
    const indeterminate = observedControlProp(node, scope, "indeterminate");
    if (indeterminate !== undefined) element.indeterminate = indeterminate === "true";
  }
  if (element instanceof HTMLOptionElement) {
    const selected = observedControlProp(node, scope, "selected");
    if (selected !== undefined) element.selected = selected === "true";
  }
  if (element instanceof HTMLSelectElement && !element.multiple) {
    const index = Number(observedControlProp(node, scope, "selected-index"));
    if (Number.isInteger(index) && index >= -1 && index < element.options.length)
      element.selectedIndex = index;
  }
}

function applyUnresolvedPropDiagnostics(element: HTMLElement, node: Json): void {
  for (const issue of propExpressionProblems(node))
    addPlaceholderDiagnostics(element, issue.reason);
}

function applyUnresolvedSelectValue(element: HTMLElement, node: Json): void {
  if (!(element instanceof HTMLSelectElement)) return;
  const problem = expressionProblem(node.props?.value as Json | undefined);
  if (!problem) return;
  const option = document.createElement("option");
  option.value = "";
  option.textContent = placeholderLabel(problem.subject);
  option.title = problem.reason;
  option.setAttribute("aria-description", problem.reason);
  option.disabled = true;
  option.defaultSelected = true;
  option.selected = true;
  element.prepend(option);
}

function easingCss(easing: Json): string {
  if (easing.kind === "cubicBezier") return `cubic-bezier(${easing.points.join(",")})`;
  return String(easing.kind);
}

function motionCssValue(
  property: string,
  value: Json,
  input: Required<RenderInput>,
): [string, string] | undefined {
  if (property === "transform") {
    const css = transformCss(value, input);
    return css ? ["transform", css] : undefined;
  }
  if (["background", "borderColor", "color", "dotColor", "shadowColor"].includes(property)) {
    const css = scalarCss(value, input);
    const cssProperty = property === "background" ? "backgroundColor" : property;
    return css ? [cssProperty, css] : undefined;
  }
  if (["opacity", "grow", "shrink", "order", "fontWeight", "zIndex"].includes(property)) {
    const cssProperty =
      property === "grow"
        ? "flexGrow"
        : property === "shrink"
          ? "flexShrink"
          : property === "zIndex"
            ? "zIndex"
            : property;
    const css = scalarCss(value, input);
    return css ? [cssProperty, css] : undefined;
  }
  if (LENGTH_PROPERTIES.has(property)) {
    const css = scalarCss(value, input);
    if (!css) return undefined;
    const camel = property.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
    return [camel.replace(/-([a-z])/g, (_, letter: string) => letter.toUpperCase()), css];
  }
  const keyword = scalarCss(value, input);
  return keyword ? [property, keyword] : undefined;
}

function createMotion(
  motion: Json,
  element: HTMLElement,
  scope: RenderScope,
  update: () => void,
): MotionRecord | undefined {
  const from = motionCssValue(motion.property, motion.from, scope.input);
  const to = motionCssValue(motion.property, motion.to, scope.input);
  if (!from || !to) return undefined;
  const animation = element.animate([{ [from[0]]: from[1] }, { [to[0]]: to[1] }], {
    duration: Number(motion.durationMs ?? 0),
    delay: Number(motion.delayMs ?? 0),
    easing: easingCss(motion.easing),
    iterations: Number(motion.iterations ?? 1),
    fill: "both",
  });
  animation.pause();
  const record: MotionRecord = {
    motion,
    element,
    animation,
    started: false,
    scope,
  };
  const start = () => {
    if (!record.started) {
      record.started = true;
      animation.play();
    }
  };
  const trigger = motion.trigger;
  if (trigger.kind === "gesture") {
    element.addEventListener("pointerdown", start);
    element.addEventListener("mousedown", start);
  } else if (trigger.kind === "scroll") {
    const onScroll = (event: Event) => {
      if (
        event.target === element ||
        event.target === document ||
        element.contains(event.target as Node)
      )
        start();
    };
    document.addEventListener("scroll", onScroll, true);
    element.addEventListener("scroll", start);
  } else if (trigger.kind === "presence") {
    if (
      trigger.phase === "enter" ||
      (trigger.phase === "exit" && scope.input.presence === "exit")
    ) {
      queueMicrotask(start);
    }
  } else if (trigger.kind === "state") {
    const check = () => {
      if (conditionActive(trigger.condition, element, scope)) start();
    };
    const originalUpdate = update;
    void originalUpdate;
    queueMicrotask(check);
    recordStartedStateUpdater(record, check);
  }
  return record;
}

const stateMotionUpdaters = new WeakMap<MotionRecord, () => void>();
function recordStartedStateUpdater(record: MotionRecord, update: () => void): void {
  stateMotionUpdaters.set(record, update);
}

function transparentColor(css: string | undefined): boolean {
  if (!css) return true;
  const compact = css.trim().toLowerCase().replaceAll(" ", "");
  if (compact === "transparent") return true;
  if (/^#[0-9a-f]{4}$/.test(compact)) return compact.endsWith("0");
  if (/^#[0-9a-f]{8}$/.test(compact)) return compact.endsWith("00");
  return /^rgba\(0,0,0,0(?:\.0+)?\)$/.test(compact);
}

function documentBackground(
  declarations: Json[] | undefined,
  element: HTMLElement,
  scope: RenderScope,
  tokens: Map<string, Json>,
): string | undefined {
  let background: Json | undefined;
  for (const declaration of declarations ?? []) {
    if (declaration.property !== "background") continue;
    if (!conditionActive(declaration.when, element, scope)) continue;
    const resolved = resolveStyleValue(declaration.value, "background", {}, tokens);
    if (resolved.value?.kind === "color") background = resolved.value;
  }
  return background ? String(background.value) : undefined;
}

function propagateCanvasBackground(
  model: Json,
  rootElement: Element | null,
  scope: RenderScope,
  tokens: Map<string, Json>,
): void {
  const htmlStyle = model.documentStyle?.root?.style as Json[] | undefined;
  const bodyStyle = model.documentStyle?.body?.style as Json[] | undefined;
  const htmlBackground = documentBackground(htmlStyle, document.documentElement, scope, tokens);
  const bodyBackground = documentBackground(bodyStyle, document.body, scope, tokens);
  const componentBackground =
    rootElement instanceof HTMLElement ? getComputedStyle(rootElement).backgroundColor : undefined;
  const htmlCanvas = transparentColor(htmlBackground) ? undefined : htmlBackground;
  const bodyCanvas = transparentColor(bodyBackground) ? undefined : bodyBackground;
  const componentCanvas = transparentColor(componentBackground) ? undefined : componentBackground;
  if (htmlCanvas) {
    document.documentElement.style.backgroundColor = htmlCanvas;
    document.body.style.backgroundColor = "";
    return;
  }
  document.documentElement.style.backgroundColor = "transparent";
  document.body.style.backgroundColor = bodyCanvas ?? componentCanvas ?? "";
}

function expandedRootFontSize(model: Json): number | undefined {
  const length = model.documentStyle?.rootFontSize;
  if (length?.unit !== "px") return undefined;
  const value = Number(length.value);
  return Number.isFinite(value) && value > 0 ? value : undefined;
}

function archivedFontSources(face: Json, input: Required<RenderInput>): string[] {
  if (!input.assetBaseUrl) return [];
  const urls: string[] = [];
  for (const source of face.sources ?? []) {
    const asset = typeof source?.asset === "string" ? source.asset : "";
    if (!asset) continue;
    const url = new URL(asset, input.assetBaseUrl).href;
    const format =
      typeof source.format === "string" && source.format ? ` format("${source.format}")` : "";
    urls.push(`url("${url}")${format}`);
  }
  return urls;
}

function installDocumentFontFaces(model: Json, input: Required<RenderInput>): Promise<void> {
  // A font-face declaration is not by itself proof that its sheet applies to this medium.
  // Only faces execution proved screen-applicable may be installed; unknown and absent
  // evidence stays unused rather than being force-loaded.
  const loads: Promise<unknown>[] = [];
  for (const face of model.documentStyle?.fontFaces ?? []) {
    if (face.screenEvidence?.status !== "applies") continue;
    const family = typeof face.family === "string" ? face.family : "";
    const source = archivedFontSources(face, input).join(", ");
    if (!family || !source) continue;
    try {
      const font = new FontFace(family, source, {
        display: typeof face.display === "string" ? face.display : undefined,
        stretch: typeof face.stretch === "string" ? face.stretch : undefined,
        style: typeof face.style === "string" ? face.style : undefined,
        unicodeRange: typeof face.unicodeRange === "string" ? face.unicodeRange : undefined,
        weight: typeof face.weight === "string" ? face.weight : undefined,
      });
      document.fonts.add(font);
      loads.push(font.load().catch(() => undefined));
    } catch {
      // Invalid archived font evidence must not make the rest of the model unrenderable.
    }
  }
  if (!loads.length) return Promise.resolve();
  return Promise.all(loads).then(() => undefined);
}

// An executed model records the URL of the document the executor ran. Its same-origin
// resources exist only where a renderer serves that origin from the recorded build output;
// anywhere else they stay unresolved instead of being looked up by a guessed path.
function executedDocumentUrl(model: Json): URL | { problem: string } | undefined {
  const record = model.executedDocument;
  if (record === undefined || record === null) return undefined;
  if (!isObject(record)) return { problem: "executed document record is malformed" };
  try {
    return new URL(String(record.url));
  } catch {
    return { problem: "executed document URL is not a valid URL" };
  }
}

function markResourceUnresolved(
  element: HTMLElement,
  href: string,
  reason: string,
  showMarker: boolean,
): void {
  element.dataset.duiResource = "unresolved";
  element.dataset.duiResourceReason = `${href}: ${reason}`;
  setDocumentFallbackMarker(`resource ${href}`, `resource ${href}: ${reason}`, true, showMarker);
}

function expandedColorScheme(model: Json): "light" | "dark" | undefined {
  const scheme = model.documentStyle?.colorScheme;
  return scheme === "light" || scheme === "dark" ? scheme : undefined;
}

function setDocumentFallbackMarker(
  property: string,
  message: string,
  active: boolean,
  showMarker: boolean,
): void {
  const root = document.documentElement;
  const parts = (root.dataset.duiUnresolved ?? "")
    .split(" | ")
    .filter((part) => part && !part.startsWith(`${property}:`));
  if (active) parts.push(message);
  if (parts.length) root.dataset.duiUnresolved = parts.join(" | ");
  else delete root.dataset.duiUnresolved;
  root.classList.toggle("dui-unresolved", showMarker && parts.length > 0);
}

function applyDocumentColorScheme(model: Json, input: Required<RenderInput>): void {
  const explicit = input.colorScheme === "light" || input.colorScheme === "dark";
  const proven = expandedColorScheme(model);
  input.colorScheme = explicit ? input.colorScheme : (proven ?? "light");
  const dark = input.colorScheme === "dark";
  const rootStyle = document.documentElement.style;
  rootStyle.setProperty("--dui-placeholder-ink", dark ? "#d4d4d4" : "#525252");
  rootStyle.setProperty("--dui-placeholder-border", dark ? "#707070" : "#737373");
  rootStyle.setProperty("--dui-placeholder-fill", dark ? "#242424" : "#f5f5f5");
  rootStyle.setProperty(
    "--dui-placeholder-hatch",
    dark ? "rgba(255,255,255,.055)" : "rgba(0,0,0,.045)",
  );
  setDocumentFallbackMarker(
    "colorScheme",
    "colorScheme: document color scheme is unproven; using the visible light fallback",
    !explicit && proven === undefined,
    input.unresolvedLabels,
  );
}

function applyDocumentRootFontSize(model: Json, input: Required<RenderInput>): void {
  const proven = expandedRootFontSize(model);
  input.rootFontSize = proven ?? 16;
  document.documentElement.style.fontSize = `${input.rootFontSize}px`;
  setDocumentFallbackMarker(
    "rootFontSize",
    "rootFontSize: document root font size is unproven; using the visible 16px fallback",
    proven === undefined,
    input.unresolvedLabels,
  );
}

/**
 * `rlh` is the line height of the root element (CSS Values 4 §6.1.2). The root of the model is
 * that element, but the page has its own around it, so the page's one gets the same line
 * height and, for `normal`, the same font. The canvas and the scrollbars of the page follow
 * the color scheme of the root element as well (CSS Color Adjust 1 §2.2).
 */
function carryRootStyle(modelRoot: Element): void {
  const page = document.documentElement.style;
  // Reads `rlh` in the root's own style against the initial value, as CSS does.
  page.lineHeight = "";
  page.fontFamily = "";
  page.colorScheme = "";
  const { lineHeight, fontFamily, colorScheme } = getComputedStyle(modelRoot);
  page.lineHeight = lineHeight;
  page.fontFamily = fontFamily;
  if (colorScheme !== "normal") page.colorScheme = colorScheme;
}

function htmlStyleForInheritance(model: Json): Json[] {
  return (model.documentStyle?.root?.style as Json[] | undefined) ?? [];
}

function bodyStyleForInheritance(model: Json): Json[] {
  return (model.documentStyle?.body?.style as Json[] | undefined) ?? [];
}

function renderModel(model: Json, mount: HTMLElement, rawInput?: RenderInput): void {
  ensureRendererCss();
  ensureBuiltCustomPropertyCss(model);
  let focused: HTMLElement | undefined;
  // The first DOM text of each model text node, where a selection can start or end.
  const textNodes = new Map<string, Text>();
  const input = normalizeInput(rawInput);
  const unprovenFonts = unprovenScreenFontFamilies(model);
  const fontsSettled = installDocumentFontFaces(model, input);
  const symbolFontsSettled = installSymbolFonts(model, input.assetBaseUrl);
  applyDocumentRootFontSize(model, input);
  applyDocumentColorScheme(model, input);
  const component = input.component
    ? model.components?.find((entry: Json) => entry.id === input.component)
    : model.components?.[0];
  mount.textContent = "";
  if (!component) {
    mount.append(placeholder("missing component", "", "component"));
    return;
  }
  const tokens = new Map<string, Json>(
    (model.tokens ?? []).map((token: Json) => [token.id, token]),
  );
  const customProperties = builtCustomPropertyNames(model);
  const layoutReadUnknown = (model.diagnostics ?? []).some(
    (entry: Json) => entry?.code === "layout-read-unknown",
  );
  const slots: Record<string, unknown> = { ...input.slots };
  for (const slot of component.slots ?? []) {
    if (!(slot.id in slots))
      slots[slot.id] = evaluateExpr(slot.initial, { component, slots, input });
    if (!(slot.name in slots)) slots[slot.name] = slots[slot.id];
  }
  const scope: RenderScope = {
    component,
    slots,
    input,
    remoteResourceUrls: remoteCopyUrls(model),
  };
  const rendered: RenderedElement[] = [];
  const canvasBudget = { remaining: 8 };
  const targets = new Map<string, HTMLElement>();
  const motions: MotionRecord[] = [];
  // Drawings that paint among the children of their element, which are drawn once those are.
  const hostedDrawings: { element: HTMLElement; drawing: Json }[] = [];
  let pendingImageLoads = 0;
  let resolveImagesSettled: () => void = () => undefined;
  const imagesSettled = new Promise<void>((resolve) => {
    resolveImagesSettled = resolve;
  });
  const imageSettled = () => {
    pendingImageLoads -= 1;
    if (pendingImageLoads === 0) resolveImagesSettled();
  };
  const lazyImages: { image: HTMLImageElement; settle: () => void }[] = [];
  /** Boxes the model puts in the top layer; they are shown as popovers once mounted. */
  const topLayers: HTMLElement[] = [];
  const executedDocument = executedDocumentUrl(model);
  const resourceLoads: Promise<void>[] = [];
  const labelLayer = document.createElement("div");
  labelLayer.className = "dui-unresolved-layer";
  let rootElement: Element | null = null;

  const reapply = () => {
    if (rootElement) carryRootStyle(rootElement);
    for (const entry of rendered) {
      const computed = computeStyleValues(
        entry.node,
        entry.element,
        entry.parentValues,
        entry.scope,
        tokens,
        customProperties,
        layoutReadUnknown,
      );
      addUnprovenFontFamilyEvidence(computed.values, computed.unresolved, unprovenFonts);
      containUncertainPercentTransform(computed.values, computed.unresolved);
      neutralizeUncertainPosition(
        computed.values,
        computed.unresolved,
        computed.positioningUnknown,
        inlinePositioningOverrides(entry.node, entry.scope),
      );
      applyResolvedStyle(
        entry.element,
        computed.values,
        input,
        entry.node.role,
        computed.unresolved,
        entry.node.marker as Json | undefined,
      );
      applyReplacedContentFit(
        entry.element,
        entry.node,
        computed.values,
        input,
        entry.scope,
        computed.unresolved,
      );
      applyInlineStyleProp(entry.element, entry.node, entry.scope);
      clearUncertainPositionStyles(entry.element, computed.unresolved);
      if (entry.presenceUnproven) {
        clearSolidPaint(entry.element);
      }
      neutralizeUnprovenReplacedSize(
        entry.element,
        entry.node,
        computed.values,
        computed.unresolved,
      );
      applyImageFallbackDimensions(entry, computed.values);
      const unresolved = elementUnresolvedIssues(entry.node, computed.unresolved);
      entry.unresolved = unresolved;
      const hasUnresolvedVisibility = unresolved.some((issue) => issue.property === "visibility");
      entry.element.dataset.duiUnresolved = unresolvedDataset(unresolved);
      setFontEvidenceDataset(entry.element, unresolved);
      setPositioningDataset(entry.element, unresolved);
      entry.element.classList.toggle(
        "dui-unresolved",
        (input.unresolvedLabels && unresolved.length > 0) || hasUnresolvedVisibility,
      );
      updateUnresolvedLabel(entry.label, unresolved, input.unresolvedLabels);
    }
    if (!input.nativeColumns) layoutMulticolContainers(mount);
    drawStrokesApart(mount);
    stackLaneGrids(mount);
    growTableColumns(mount);
    markRegionPlaceholders(mount);
    positionUnresolvedLabels(rendered, labelLayer, mount);
    propagateCanvasBackground(model, rootElement, scope, tokens);
    for (const record of motions) {
      const updater = stateMotionUpdaters.get(record);
      updater?.();
    }
  };

  const replaceImageWithPlaceholder = (image: HTMLImageElement, node: Json): void => {
    if (!image.parentNode) return;
    const replacement = placeholder(
      "image asset failed to load",
      String(node.location?.file ?? ""),
      "image",
    );
    copyImageLayoutToPlaceholder(image, replacement);
    image.parentNode.replaceChild(replacement, image);
    const entry = rendered.find((candidate) => candidate.element === image);
    if (entry) entry.element = replacement;
    if (node.id) targets.set(node.id, replacement);
    reapply();
  };

  const watchImageAsset = (image: HTMLImageElement, node: Json): void => {
    const lazyIntersection = evaluateExpr(
      node.props?.["data-dui-lazy-intersection"] as Json,
      scope,
    );
    const counted =
      image.getAttribute("loading")?.toLowerCase() !== "lazy" ||
      lazyIntersection === "intersecting";
    if (counted) pendingImageLoads += 1;
    let settled = false;
    const settle = () => {
      if (settled) return;
      settled = true;
      if (counted) imageSettled();
    };
    const failed = () => {
      if (settled) return;
      replaceImageWithPlaceholder(image, node);
      settle();
    };
    if (counted && image.getAttribute("loading")?.toLowerCase() === "lazy")
      lazyImages.push({ image, settle });
    image.addEventListener("error", failed, { once: true });
    image.addEventListener("load", settle, { once: true });
    window.addEventListener(
      "load",
      () => {
        if (settled || !image.complete) return;
        if (image.naturalWidth > 0) settle();
        else failed();
      },
      { once: true },
    );
    queueMicrotask(() => {
      if (settled || !image.complete) return;
      if (image.naturalWidth > 0) settle();
      else failed();
    });
  };

  // Executed `<link>` hrefs are the document's own URLs, as in a browser. They load only when
  // this page runs at the executed document's origin, which the renderer serves from the
  // recorded build output. Otherwise, and when a served file fails to load, the link is
  // marked unresolved on the element and on the document.
  const watchExecutedResource = (link: HTMLLinkElement): void => {
    if (!executedDocument) return;
    const href = link.getAttribute("href");
    if (!href) return;
    const unresolved = (reason: string) => {
      link.dataset.duiExecutedHref = href;
      link.removeAttribute("href");
      markResourceUnresolved(link, href, reason, input.unresolvedLabels);
    };
    if (!(executedDocument instanceof URL)) {
      unresolved(executedDocument.problem);
      return;
    }
    let resolved: URL;
    try {
      resolved = new URL(href, executedDocument);
    } catch {
      unresolved("href is not a valid URL");
      return;
    }
    // Only stylesheets change what is drawn. Other links (icons, preloads) keep the
    // document's URL and are not loaded or marked.
    if (!link.relList.contains("stylesheet")) return;
    const remote = resolved.origin !== executedDocument.origin;
    // A remote stylesheet loads only from the copy dui recorded for it, which the renderer
    // answers when it serves the executed document's origin (#935). It is never fetched.
    if (window.location.origin !== executedDocument.origin) {
      unresolved(
        remote
          ? "remote stylesheets load only from recorded copies, which this renderer does not serve"
          : "the executed document origin is not served to this renderer",
      );
      return;
    }
    resourceLoads.push(
      new Promise<void>((resolve) => {
        link.addEventListener("load", () => resolve(), { once: true });
        link.addEventListener("error", () => resolve(), { once: true });
      }),
    );
    link.addEventListener(
      "error",
      () =>
        markResourceUnresolved(
          link,
          href,
          remote
            ? "no recorded copy of this remote stylesheet could be loaded"
            : "the served file could not be loaded",
          input.unresolvedLabels,
        ),
      { once: true },
    );
  };

  const renderNode = (
    node: Json,
    parentValues: StyleValues,
    textOnlyHost?: HTMLElement,
    parentNamespace: NamespaceContext = "html",
  ): Node => {
    if (node.kind === "text") {
      const fragment = document.createDocumentFragment();
      let text = "";
      const flushText = () => {
        if (!text) return;
        const shown = document.createTextNode(text);
        fragment.append(shown);
        if (typeof node.id === "string" && !textNodes.has(node.id)) textNodes.set(node.id, shown);
        text = "";
      };
      for (const part of node.parts ?? []) {
        const problem = expressionProblem(part as Json);
        if (problem) {
          flushText();
          if (textOnlyHost) {
            addPlaceholderDiagnostics(textOnlyHost, problem.reason);
            fragment.append(document.createTextNode(placeholderLabel(problem.subject)));
          } else {
            fragment.append(
              placeholder(problem.reason, String(node.location?.file ?? ""), problem.subject),
            );
          }
          continue;
        }
        const value = evaluateExpr(part as Json, scope);
        if (value === undefined || value === null) continue;
        text += typeof value === "string" ? value : JSON.stringify(value);
      }
      flushText();
      return fragment;
    }
    if (node.kind === "placeholder") {
      const subject =
        typeof node.subject === "string" && node.subject ? node.subject : "placeholder";
      const reason = String(node.reason ?? "placeholder");
      if (textOnlyHost) {
        addPlaceholderDiagnostics(textOnlyHost, reason);
        return document.createTextNode(placeholderLabel(subject));
      }
      return placeholder(reason, String(node.location?.file ?? ""), subject);
    }
    if (node.kind === "fragment") {
      const fragment = document.createDocumentFragment();
      for (const child of node.children ?? [])
        fragment.append(renderNode(child, parentValues, textOnlyHost, parentNamespace));
      return fragment;
    }
    if (node.symbol) {
      const from = { syntax: "userAgent", text: "symbol", location: node.location };
      const drawn = symbolNode(node, from);
      return drawn
        ? renderNode(drawn, parentValues, textOnlyHost, parentNamespace)
        : placeholder(
            "no picture of this symbol",
            String(node.location?.file ?? ""),
            String(node.symbol.name),
          );
    }
    const imageNode = node.tag === "img" || node.role === "image";
    const imageAsset = imageNode ? evaluateExpr(node.props?.assetSrc as Json, scope) : undefined;
    const missingImageBytes =
      imageNode &&
      !(
        (typeof imageAsset === "string" &&
          imageAsset.length > 0 &&
          scope.input.assetBaseUrl.length > 0) ||
        recordedRemoteImageUrl(node, scope) !== undefined
      );
    const recorded =
      node.tag === "canvas" && node.props?.["data-dui-canvas-status"]?.value === "recorded";
    // A drawing in the model is drawn from the model; the recorded frame is the fallback.
    const hosted = node.drawing && drawsChildren(node.drawing);
    const drawn = node.drawing && !hosted ? paintDrawing(document, node.drawing) : undefined;
    if (drawn) {
      const base = scope.input.assetBaseUrl;
      resourceLoads.push(
        drawingAssets(document, node.drawing, base).then((pictures) => {
          if (pictures.size) paintDrawing(document, node.drawing, pictures, drawn);
        }),
      );
    }
    const frame =
      drawn ?? (recorded ? replayCanvasFrame(document, node.props, canvasBudget) : undefined);
    const canvasReason =
      drawn || hosted
        ? undefined
        : recorded && !frame
          ? CANVAS_UNRENDERABLE_REASON
          : unrenderableCanvasReason(node, scope);
    const childlessPackageBoundary =
      typeof node.module === "string" &&
      node.module.length > 0 &&
      !node.role &&
      !(node.children?.length ?? 0) &&
      parentNamespace === "html";
    const element =
      frame ??
      (missingImageBytes
        ? placeholder(
            "image bytes were not materialized",
            String(node.location?.file ?? ""),
            "image",
          )
        : canvasReason
          ? placeholder(
              `unrenderable (${canvasReason})`,
              String(node.location?.file ?? ""),
              "canvas",
            )
          : childlessPackageBoundary
            ? placeholder(
                "package component implementation is not described",
                String(node.location?.file ?? ""),
                typeof node.tag === "string" && node.tag ? node.tag : "component",
              )
            : createElementForTag(
                node.kind === "layer" || hosted ? "div" : roleTag(node, parentNamespace),
                parentNamespace,
              ));
    element.dataset.duiNode = node.id;
    if (typeof node.module === "string" && node.module) element.dataset.duiModule = node.module;
    if (missingImageBytes && typeof node.tag === "string")
      element.dataset.duiReplacedTag = node.tag.toUpperCase();
    if (node.id) targets.set(node.id, element);
    if (hosted && element instanceof HTMLElement)
      hostedDrawings.push({ element, drawing: node.drawing });
    applyProps(element, node, scope);
    // Generated strings are data. Never interpolate them into a style sheet.
    for (const side of ["before", "after"] as const) {
      // A generated box is drawn as a child below; its text must not appear twice.
      const text = node.generatedBoxes ? undefined : node.generatedText?.[side]?.text;
      if (typeof text === "string" && text) element.setAttribute("data-dui-" + side, text);
    }
    if (missingImageBytes || canvasReason || childlessPackageBoundary)
      element.classList.add("dui-placeholder");
    if (!missingImageBytes && element instanceof HTMLImageElement) watchImageAsset(element, node);
    if (element instanceof HTMLLinkElement) watchExecutedResource(element);
    applyUnresolvedPropDiagnostics(element, node);
    applyUnresolvedSelectValue(element, node);

    const computed = computeStyleValues(
      node,
      element,
      parentValues,
      scope,
      tokens,
      customProperties,
      layoutReadUnknown,
    );
    addUnprovenFontFamilyEvidence(computed.values, computed.unresolved, unprovenFonts);
    const topLayer = keywordCss(computed.values.topLayer);
    if (topLayer === "auto" && element instanceof HTMLElement) topLayers.push(element);
    if (topLayer === "painted")
      computed.unresolved.push({
        property: "topLayer",
        text: "topLayer: painted",
        reason: "CSS moves a box of the top layer out of its place, so it is drawn in its place",
      });
    containUncertainPercentTransform(computed.values, computed.unresolved);
    neutralizeUncertainPosition(
      computed.values,
      computed.unresolved,
      computed.positioningUnknown,
      inlinePositioningOverrides(node, scope),
    );
    const childValues = computed.values;
    const label = document.createElement("small");
    label.className = "dui-unresolved-label";
    label.hidden = true;
    const imageFallback = imageNode
      ? imageFallbackDimensions(node, scope)
      : canvasReason
        ? canvasFallbackDimensions(node, scope)
        : undefined;
    const renderedEntry: RenderedElement = {
      element,
      node,
      parentValues,
      scope,
      label,
    };
    if (imageFallback) {
      renderedEntry.imageFallbackWidth = imageFallback.width;
      renderedEntry.imageFallbackHeight = imageFallback.height;
    }
    renderedEntry.presenceUnproven = childlessPackageBoundary;
    rendered.push(renderedEntry);
    applyResolvedStyle(
      element,
      computed.values,
      input,
      node.role,
      computed.unresolved,
      node.marker as Json | undefined,
    );
    for (const [key, pseudo] of PSEUDO_BOXES) {
      const box = node.generatedBoxes?.[key] as Json | undefined;
      if (!box) continue;
      // The box's style is resolved on a scratch child like any element, then moved to a
      // rule the browser applies to the pseudo-element.
      const scratch = document.createElement("span");
      element.append(scratch);
      const own = computeStyleValues(
        box,
        scratch,
        childValues,
        scope,
        tokens,
        customProperties,
        layoutReadUnknown,
      );
      applyResolvedStyle(scratch, own.values, input, undefined, own.unresolved, undefined);
      scratch.remove();
      pseudoRule(element, pseudo, scratch.style);
      computed.unresolved.push(...own.unresolved);
    }
    const highlight = highlightStyle(node, scope);
    if (highlight) {
      // Only the declared properties go into the rule: what it leaves out the browser takes
      // from the parent's highlight or the text (CSS Pseudo 4 §3.5).
      const scratch = document.createElement("span");
      element.append(scratch);
      const own = computeStyleValues(
        highlight,
        scratch,
        {},
        scope,
        tokens,
        customProperties,
        layoutReadUnknown,
      );
      applyResolvedStyle(scratch, own.values, input, undefined, own.unresolved, undefined);
      scratch.remove();
      pseudoRule(element, "selection", scratch.style);
      computed.unresolved.push(...own.unresolved);
    }
    applyReplacedContentFit(element, node, computed.values, input, scope, computed.unresolved);
    applyInlineStyleProp(element, node, scope);
    const foreground = foregroundOverlay(
      element,
      node,
      computed.values,
      input,
      computed.unresolved,
    );
    clearUncertainPositionStyles(element, computed.unresolved);
    if (renderedEntry.presenceUnproven) {
      clearSolidPaint(element);
    }
    neutralizeUnprovenReplacedSize(element, node, computed.values, computed.unresolved);
    applyImageFallbackDimensions(renderedEntry, computed.values);
    const unresolved = elementUnresolvedIssues(node, computed.unresolved);
    const hasUnresolvedVisibility = unresolved.some((issue) => issue.property === "visibility");
    element.dataset.duiUnresolved = unresolvedDataset(unresolved);
    setFontEvidenceDataset(element, unresolved);
    setPositioningDataset(element, unresolved);
    element.classList.toggle(
      "dui-unresolved",
      (input.unresolvedLabels && unresolved.length > 0) || hasUnresolvedVisibility,
    );
    const childTextOnlyHost = textOnlyHost ?? (textOnlyElement(element) ? element : undefined);
    const childNamespace = childNamespaceContext(element);
    // Canvas children are fallback content that a browser with canvas support never paints.
    // The content list of a flex or grid `::before` or `::after` box is one anonymous block
    // item (CSS Generated Content 3 §2), which a plain block wrapper reproduces.
    const holder =
      (node.tag === "dui:before" || node.tag === "dui:after") &&
      /^(inline-)?(flex|grid)$/.test(element.style.display)
        ? element.appendChild(document.createElement("div"))
        : element;
    if (!canvasReason && !frame)
      for (const child of [
        node.generatedBoxes?.before,
        ...(node.children ?? []),
        node.generatedBoxes?.after,
      ].filter(Boolean))
        holder.append(renderNode(child, childValues, childTextOnlyHost, childNamespace));
    if (foreground) element.append(foreground);
    if (element instanceof HTMLSelectElement) {
      const value = evaluateExpr(node.props?.value as Json, scope);
      if (typeof value === "string" || typeof value === "number") element.value = String(value);
    }
    applyObservedControlState(element, node, scope);
    if (observedControlProp(node, scope, "focused") !== undefined) focused = element;
    updateUnresolvedLabel(label, unresolved, input.unresolvedLabels);
    labelLayer.append(label);
    return element;
  };

  const documentValues: StyleValues = {};
  const tokensForDocument = tokens;
  for (const declarations of [htmlStyleForInheritance(model), bodyStyleForInheritance(model)]) {
    for (const declaration of declarations) {
      if (declaration.property !== "color") continue;
      if (!conditionActive(declaration.when, document.body, scope)) continue;
      const resolved = resolveStyleValue(declaration.value, "color", {}, tokensForDocument);
      if (resolved.value) documentValues.color = resolved.value;
    }
  }
  const renderedRoot = renderNode(component.root, documentValues);
  const selectText = () => selectModelText(model.textSelection, textNodes);
  const documentRootScope = renderedRoot instanceof Element ? renderedRoot : mount;
  documentRootScope.setAttribute(MODEL_ROOT_ATTRIBUTE, "");
  mount.append(renderedRoot, labelLayer);
  // `topLayer: auto` is a box of the top layer (CSS Position 4 §3): an open manual popover is
  // one, without the backdrop a modal dialog adds. Its own styles replace those of the popover.
  for (const element of topLayers) {
    if (!element.hasAttribute("popover")) element.setAttribute("popover", "manual");
    element.showPopover();
  }
  // The element that has the focus shows its text cursor, and its ring when it has one.
  focused?.focus({ preventScroll: true });
  selectText();
  const unverifiedMarker = unverifiedScreenMarker(model);
  if (unverifiedMarker) mount.append(unverifiedMarker);
  rootElement = mount.firstElementChild;
  reapply();
  for (const motion of model.motion ?? []) {
    const element = targets.get(motion.target);
    if (!element) continue;
    const record = createMotion(motion, element, scope, reapply);
    if (record) motions.push(record);
  }

  const events = [
    "mouseover",
    "mouseout",
    "mousedown",
    "mouseup",
    "focusin",
    "focusout",
    "scroll",
    "resize",
  ];
  for (const name of events) window.addEventListener(name, reapply, true);
  window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", reapply);
  (window as any).__duiRenderWeb = {
    reapply,
    /** The reasons for everything this renderer left out. */
    unresolvedReasons(): string[] {
      const reasons = rendered.flatMap((entry) =>
        (entry.unresolved ?? []).map((issue) => `${issue.property ?? issue.text}: ${issue.reason}`),
      );
      return [...new Set(reasons)];
    },
    setMotionTime(id: string, time: number) {
      const record = motions.find((entry) => entry.motion.id === id);
      if (!record || !record.started) return false;
      record.animation.pause();
      record.animation.currentTime = time;
      return true;
    },
    motionStarted(id: string) {
      return motions.find((entry) => entry.motion.id === id)?.started === true;
    },
  };
  // A lazy image this page does not render (for example inside `display: none`) never
  // intersects the viewport, so the browser never fetches it (HTML "lazy loading" steps). It
  // is drawn exactly as the browser draws it, with no box, and stops holding the capture.
  for (const { image, settle } of lazyImages)
    if (!image.complete && image.getClientRects().length === 0) settle();
  if (pendingImageLoads === 0) resolveImagesSettled();
  (window as any).__duiRenderSettled = Promise.all([
    imagesSettled,
    fontsSettled,
    symbolFontsSettled,
    ...resourceLoads,
  ]).then(async () => {
    reapply();
    for (const { element, drawing } of hostedDrawings)
      await hostDrawing(element, drawing, targets, input.assetBaseUrl);
    // Restore once, after resources settle. Reapplying on scroll would fight the user.
    if (!(executedDocument instanceof URL)) return;
    let moved = false;
    for (const { node, element } of rendered) {
      const offset = readElementScroll(model.executedDocument, node.props);
      if (!offset || node.tag === "body" || node.tag === "html") continue;
      const restored = restoreElementScroll(element, offset);
      element.dataset.duiScrollStatus = restored ? "restored" : "unresolved";
      moved ||= restored;
    }
    if (moved) positionUnresolvedLabels(rendered, labelLayer, mount);
  });
  (window as any).__duiRenderReady = true;
}

function installDocument(name: string, model: Json, input?: RenderInput): void {
  const mount = document.getElementById(name);
  if (!mount) throw new Error(`missing #${name}`);
  renderModel(model, mount, input);
}

function embeddedJson(id: string): unknown {
  const element = document.getElementById(id);
  if (!element) return undefined;
  return JSON.parse(element.textContent ?? "null");
}

function renderEmbedded(): void {
  const model = embeddedJson("dui-model") as Json;
  const input = (embeddedJson("dui-input") ?? {}) as RenderInput;
  installDocument("dui-target", model, input);
}

if (typeof window !== "undefined") {
  (window as any).DuiRenderWeb = {
    renderModel,
    installDocument,
    renderEmbedded,
  };
  if (document.getElementById("dui-model")) renderEmbedded();
}
