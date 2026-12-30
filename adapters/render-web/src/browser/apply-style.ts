import {
  applyVectorViewBox,
  borderSpacingCss,
  edgeCutout,
  elevationCss,
  Json,
  keywordCss,
  LENGTH_PROPERTIES,
  lineStrut,
  nativeBox,
  nativeText,
  RenderInput,
  scalarCss,
  simpleCss,
  StyleValues,
  UnresolvedIssue,
} from "./values.js";
import {
  flexBasisCss,
  gridAreasCss,
  gridLineCss,
  isDefiniteGridLine,
  sizeCss,
  trackCss,
} from "./sizes-grid.js";
import {
  applyBorderImage,
  applyFillLayers,
  applyImageSlice,
  applyMaskBorder,
  applyMaskLayers,
  applyOffsetPath,
  applyReflection,
  filterCss,
} from "./fills.js";
import { seenFromLongerSide, transformCss } from "./transforms-clips.js";
import { applyPathTrim, applyVectorPaint, markStrokeApart } from "./vector-paint.js";
import { applyBoxShape, applyClipShape, applyImageCrop, applyWrapShape } from "./shapes.js";
import { elementLengthPx, ownLengthPx } from "./element-lengths.js";
import { markDecorationArea } from "./decoration-area-spec.js";
import { multicolLengthCss, numericStyleNumber } from "./multicol.js";
import { IMAGE_TURNS } from "./image-turn.js";
import { applyListMarker } from "./list-markers.js";

// A childless package boundary is only a presence-unproven placeholder: the package may render no
// host element at all, so it must never masquerade as solid UI. Proven geometry still applies —
// it is the best available evidence for where the host would be — but every declaration that
// paints solid pixels is cleared so the box stays an outline with its reason.
export function clearSolidPaint(element: HTMLElement): void {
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
 * The model's line spacing lies between two lines only. A taller CSS line also adds about half
 * of it above the first line and the rest below the last one, so a block of text takes both
 * back. Chrome rounds the part above, so it is measured.
 */
export function applyLineSpacing(element: HTMLElement, base: string, spacing: string): void {
  const { style } = element;
  const computed = getComputedStyle(element);
  style.lineHeight = base;
  const lineHeight = Number.parseFloat(computed.lineHeight);
  const text = [...element.childNodes].find((node) => node.nodeType === Node.TEXT_NODE);
  const firstLine = (): number => {
    if (!text) return 0;
    const range = document.createRange();
    range.selectNodeContents(text);
    const [line] = range.getClientRects();
    return line ? line.top - element.getBoundingClientRect().top : 0;
  };
  const top = firstLine();
  style.setProperty("--dui-line-height", `${lineHeight}px`);
  style.lineHeight = `calc(${base} + ${spacing})`;
  const added = Number.parseFloat(computed.lineHeight) - lineHeight;
  if (
    !added ||
    !text ||
    !["block", "inline-block", "list-item", "flow-root"].includes(computed.display)
  )
    return;
  element.dataset.duiLineSpacing = "";
  const above = firstLine() - top;
  style.setProperty("--dui-line-spacing-above", `${-above}px`);
  style.setProperty("--dui-line-spacing-below", `${above - added}px`);
}

/** A model elevation of zero, or a keyword: nothing to draw. */
export function isSurfaceElevation(value: Json): boolean {
  return value.kind === "keyword" || (value.kind === "length" && Number(value.value) === 0);
}

/**
 * A model elevation as a length in CSS pixels, resolved by the browser on the element, so
 * font units come from its own font and root units from the root.
 */
function elevationPx(
  element: HTMLElement,
  elevation: Json | undefined,
  input: Required<RenderInput>,
): Json | undefined {
  if (elevation?.kind !== "clamp" && elevation?.kind !== "length") return elevation;
  const css = scalarCss(elevation, input);
  const px = css === undefined ? undefined : elementLengthPx(element, css);
  return px === undefined ? elevation : { kind: "length", value: px, unit: "px" };
}

/**
 * The lengths a percentage has no base for: a border width, a backdrop blur, an elevation, a
 * shadow.
 */
const WITHOUT_PERCENT_BASE = [
  "elevation",
  "borderWidth",
  "borderTopWidth",
  "borderRightWidth",
  "borderBottomWidth",
  "borderLeftWidth",
  "backdropBlur",
];
const SHADOW_LENGTHS = ["shadowX", "shadowY", "shadowBlur", "shadowSpread"];

/**
 * The values without the lengths in percent that have no base, each reported. A shadow with
 * one such length is not drawn at all, since its other parts alone are not the shadow.
 */
function withoutPercentBase(values: StyleValues, unresolved: UnresolvedIssue[]): StyleValues {
  const isPercent = (property: string) =>
    values[property]?.kind === "length" && values[property]?.unit === "percent";
  const shadowless = SHADOW_LENGTHS.some(isPercent);
  const dropped = [
    ...WITHOUT_PERCENT_BASE.filter(isPercent),
    ...(shadowless ? [...SHADOW_LENGTHS, "shadowColor"] : []),
  ];
  if (dropped.length === 0) return values;
  for (const property of dropped.filter(isPercent))
    unresolved.push({
      property,
      text: `${property}: ${Number(values[property]?.value)}%`,
      reason: "a percentage has no base for this property",
    });
  return Object.fromEntries(
    Object.entries(values).filter(([property]) => !dropped.includes(property)),
  ) as StyleValues;
}

export function applyResolvedStyle(
  element: HTMLElement,
  given: StyleValues,
  input: Required<RenderInput>,
  roleDefault?: string,
  unresolved: UnresolvedIssue[] = [],
  marker?: Json,
): void {
  const values = withoutPercentBase(given, unresolved);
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
          : // The inherited line height without the spacing of an outer element.
            (scalarCss(lineHeight, input) ?? "var(--dui-line-height, 1lh)");
      applyLineSpacing(element, base, spacing);
    }
  } else if (lineHeight?.kind === "number") {
    style.lineHeight = String(lineHeight.value);
  } else {
    setLength("line-height", "lineHeight");
  }
  setLength("letter-spacing", "letterSpacing");
  // Inherited through a custom property, which the pass of src/letter-spacing-edges.ts reads.
  const edges = keywordCss(values.letterSpacingEdges);
  if (edges === "trim" || edges === "keep") {
    style.setProperty("--dui-letter-spacing-edges", edges);
    element.dataset.duiLetterSpacingEdges = edges;
  }
  // Read by the pass of src/text-width-rounding.ts, also inherited.
  const rounding = keywordCss(values.textWidthRounding);
  if (rounding) {
    style.setProperty("--dui-text-width-rounding", rounding);
    element.dataset.duiTextWidthRounding = rounding;
  }
  // Read by the pass of src/glyph-advance-rounding.ts, also inherited.
  const glyphRounding = keywordCss(values.glyphAdvanceRounding);
  if (glyphRounding) {
    style.setProperty("--dui-glyph-advance-rounding", glyphRounding);
    element.dataset.duiGlyphAdvanceRounding = glyphRounding;
  } else delete element.dataset.duiGlyphAdvanceRounding;
  // Read by the pass of src/lens-magnification.ts; the rows of a wheel are not curved here.
  const lens = values.lensMagnification;
  delete element.dataset.duiLensMagnification;
  delete element.dataset.duiWheelOffAxis;
  if (lens?.kind === "number" && lens.value !== 1) {
    const curved = values.wheelCurvature && keywordCss(values.wheelCurvature) !== "none";
    if (curved)
      unresolved.push({
        property: "lensMagnification",
        text: `lensMagnification: ${lens.value}`,
        reason: "the lens of a wheel enlarges a row on the cylinder, which is not drawn",
      });
    else {
      element.dataset.duiLensMagnification = String(lens.value);
      const offAxis = values.wheelOffAxis;
      if (offAxis?.kind === "number") element.dataset.duiWheelOffAxis = String(offAxis.value);
    }
  }
  // Read by the pass of src/shrink-order.ts, which serves the items one after the other.
  const order = keywordCss(values.shrinkOrder);
  if (order === "last-first") element.dataset.duiShrinkOrder = order;
  else delete element.dataset.duiShrinkOrder;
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
  setKeyword("caption-side", "captionSide");
  const borderSpacing = borderSpacingCss(values.borderSpacing, input);
  if (borderSpacing) style.setProperty("border-spacing", borderSpacing);
  const verticalAlign = keywordCss(values.verticalAlign);
  if (verticalAlign === "baseline-middle")
    style.setProperty("vertical-align", "-webkit-baseline-middle");
  else if (verticalAlign === "text-middle" || verticalAlign === "line-middle")
    applyMiddleAlign(element, verticalAlign, values, unresolved);
  else {
    setKeyword("vertical-align", "verticalAlign");
    setLength("vertical-align", "verticalAlign");
  }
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
  const behind = filterCss(values.backdropBlur, input, unresolved, "backdropBlur");
  if (behind) write("backdrop-filter", behind, "backdropBlur");
  else if (blur) write("backdrop-filter", `blur(${blur})`, "backdropBlur");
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

  if (values.fillLayers) applyFillLayers(style, "fillLayers", values.fillLayers, input, unresolved);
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
    // A tile size alone is a background-size without an image, which paints nothing.
    (values.dotRadius || values.dotColor)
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
    write("box-shadow", shadow, "shadowBlur");
  }
  // The elevation's shadows lie under the box's own.
  const light = keywordCss(values.elevationLight) ?? "levels";
  const raised = elevationCss(
    light === "levels" ? elevationPx(element, values.elevation, input) : undefined,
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
          ? "only the published Material levels (0, 1, 3, 6, 8 and 12 dp) are drawn"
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

  const sized = seenFromLongerSide(values.transform);
  if (sized) {
    unresolved.push({
      property: "transform",
      text: JSON.stringify(values.transform),
      reason: "render-web cannot write a perspective whose distance follows the box",
    });
  }
  const transform = sized ? undefined : transformCss(values.transform, input);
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
  // Read by the pass of src/top-layer-paint.ts; a scope makes a stacking context.
  if (keywordCss(values.topLayer) === "painted") element.dataset.duiTopLayer = "painted";
  else delete element.dataset.duiTopLayer;
  if (keywordCss(values.topLayerScope) === "painted") {
    style.isolation = "isolate";
    element.dataset.duiTopLayerScope = "";
  } else delete element.dataset.duiTopLayerScope;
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
  // Read by the turn after the images load (src/browser/image-turn.ts).
  const turn = keywordCss(values.imageOrientation);
  if (element instanceof HTMLImageElement && turn && IMAGE_TURNS[turn])
    element.dataset.duiTurn = turn;
  else delete element.dataset.duiTurn;
  nativeText(element, values, (value) => scalarCss(value, input), unresolved);
  lineStrut(element, values, (value) => ownLengthPx(value, input, element), unresolved);
  nativeBox(element, values, unresolved);
  edgeCutout(element, values, unresolved, (value) => ownLengthPx(value, input, element));
  // Read by the pass of src/interactive-frame.ts.
  const interactive = values.minInteractiveSize;
  const interactivePx = interactive ? ownLengthPx(interactive, input, element) : undefined;
  if (interactivePx && interactivePx > 0)
    element.dataset.duiMinInteractiveSize = String(interactivePx);
  else delete element.dataset.duiMinInteractiveSize;
  if (interactive && interactivePx === undefined)
    unresolved.push({
      property: "minInteractiveSize",
      text: "minInteractiveSize",
      reason: "the length is not resolved on the element",
    });
  markDecorationArea(
    element,
    values.decorationArea,
    (value) => ownLengthPx(value, input, element),
    unresolved,
  );
  applyMaskLayers(style, values.maskLayers, input, unresolved);
  applyBorderImage(style, values.borderImage, input, unresolved);
  applyMaskBorder(style, values.maskBorder, input, unresolved);
  applyReflection(style, values.reflection, input, unresolved);
  applyOffsetPath(style, values, input, unresolved);
  applyVectorViewBox(element, values.vectorViewBox, unresolved);
  const filter = filterCss(values.filter, input, unresolved, "filter");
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
export function applyMiddleAlign(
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
export function markLaneGrid(
  element: HTMLElement,
  values: StyleValues,
  unresolved: UnresolvedIssue[],
) {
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
export function applyLineClamp(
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
