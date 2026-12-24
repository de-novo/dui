import { isObject, Json, RenderScope, UnresolvedIssue } from "./values.js";
import { evaluateExpr, expressionProblem } from "./expressions.js";
import { POSITION_INSET_PROPERTIES } from "./diagnostics.js";
import { VECTOR_PAINT_CSS_PROPERTIES, vectorPaintEvidence } from "./vector-paint.js";

export function placeholder(
  reason: string,
  locationText: string,
  subject = "placeholder",
): HTMLElement {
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

export const SVG_NAMESPACE = "http://www.w3.org/2000/svg";
export const SVG_HTML_INTEGRATION_POINTS = new Set(["foreignObject", "desc", "title"]);
// MathML Core §2.1: the contents of these token elements are HTML again, as the HTML parser
// builds them (HTML §13.2.6.5, MathML text integration points).
export const MATHML_NAMESPACE = "http://www.w3.org/1998/Math/MathML";
export const MATHML_TEXT_INTEGRATION_POINTS = new Set(["mi", "mo", "mn", "ms", "mtext"]);
export type NamespaceContext = "html" | "svg" | "math";

export const SVG_ATTRIBUTE_NAMES: Record<string, string> = {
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

export function createElementForTag(tag: string, parentNamespace: NamespaceContext): HTMLElement {
  if (parentNamespace === "svg" || tag === "svg") {
    return document.createElementNS(SVG_NAMESPACE, tag) as unknown as HTMLElement;
  }
  if (parentNamespace === "math" || tag === "math") {
    return document.createElementNS(MATHML_NAMESPACE, tag) as unknown as HTMLElement;
  }
  return document.createElement(tag);
}

export function childNamespaceContext(element: HTMLElement): NamespaceContext {
  if (element.namespaceURI === MATHML_NAMESPACE)
    return MATHML_TEXT_INTEGRATION_POINTS.has(element.localName) ? "html" : "math";
  if (element.namespaceURI !== SVG_NAMESPACE) return "html";
  return SVG_HTML_INTEGRATION_POINTS.has(element.localName) ? "html" : "svg";
}

export function domAttributeName(element: HTMLElement, name: string): string {
  if (name === "className") return "class";
  if (name === "htmlFor") return "for";
  if (element instanceof SVGElement) return SVG_ATTRIBUTE_NAMES[name] ?? name;
  return name;
}

export function roleTag(node: Json, parentNamespace: NamespaceContext): string {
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

export function propExpressionProblems(node: Json): UnresolvedIssue[] {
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

export function elementUnresolvedIssues(
  node: Json,
  styleIssues: UnresolvedIssue[],
): UnresolvedIssue[] {
  return [...styleIssues, ...propExpressionProblems(node), ...drawingProblems(node.drawing)];
}

/** The paints of a drawing that no canvas style holds. */
function drawingProblems(drawing: Json | undefined): UnresolvedIssue[] {
  const bent = (paint: Json | undefined): boolean =>
    paint?.kind === "meshGradient" ||
    (paint?.kind === "composite" && (bent(paint.destination) || bent(paint.source)));
  if (!(drawing?.commands ?? []).some((command: Json) => bent(command.paint?.source))) return [];
  return [
    { property: "drawing", text: "meshGradient", reason: "a canvas has no colors on a bent grid" },
  ];
}

export const REACT_UNITLESS_STYLE_PROPERTIES = new Set([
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

export function reactStylePropertyName(name: string): string {
  if (name.startsWith("--")) return name;
  return name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
}

export function evaluatedInlineStyle(node: Json, scope: RenderScope): [string, unknown][] {
  const expression = node.props?.style as Json | undefined;
  if (!expression || expressionProblem(expression)) return [];
  const value = evaluateExpr(expression, scope);
  if (!isObject(value) || Array.isArray(value)) return [];
  return Object.entries(value);
}

export function inlineStyleCss(name: string, entry: unknown): string | undefined {
  if (entry === undefined || entry === null) return undefined;
  if (typeof entry === "number" && Number.isFinite(entry)) {
    return REACT_UNITLESS_STYLE_PROPERTIES.has(name) ? String(entry) : `${entry}px`;
  }
  if (typeof entry === "string") return entry;
  return undefined;
}

export function inlinePositioningOverrides(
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

export const MODELED_LIST_MARKER_INLINE_PROPERTIES = new Set([
  "listStyle",
  "listStyleType",
  "listStylePosition",
  "listStyleImage",
]);
export const MODEL_GATED_INLINE_STYLE_PROPERTIES = new Set(["object-fit", "object-position"]);

export function applyInlineStyleProp(element: HTMLElement, node: Json, scope: RenderScope): void {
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
