// Missing-declaration audit definitions for the Chrome oracle.
// A property is reported when Chrome exposes a non-default computed value while the
// expanded model has no active declaration that can produce that value. Used sizes
// (width/height/min/max sizes and flex-basis) are deliberately not audited here:
// Chrome serializes their used values, so almost every auto-sized element would look
// non-initial even without any missing source declaration.
export type MissingAuditProperty = {
  modelProperty: string;
  cssProperty: string;
  initial?: string | string[];
  inherited?: boolean;
  covers?: string[];
  currentColorInitial?: boolean;
};

const side = (
  modelPrefix: string,
  cssPrefix: string,
  initial: string,
  shorthand: string,
): MissingAuditProperty[] =>
  ["Top", "Right", "Bottom", "Left"].map((sideName) => ({
    modelProperty: `${modelPrefix}${sideName}`,
    cssProperty: `${cssPrefix}${sideName}`,
    initial,
    covers: [shorthand],
  }));

export const missingAuditProperties: MissingAuditProperty[] = [
  { modelProperty: "display", cssProperty: "display", initial: "inline" },
  { modelProperty: "position", cssProperty: "position", initial: "static" },
  { modelProperty: "zIndex", cssProperty: "zIndex", initial: "auto" },
  // Insets (top/right/bottom/left) are deliberately not missing-audited. CSSOM
  // resolves them to used offsets for rendered elements, so Chrome reports 0px
  // even for the initial auto on a positioned element. A px value therefore does
  // not discriminate a missing source declaration from used-value serialization.
  { modelProperty: "boxSizing", cssProperty: "boxSizing", initial: "content-box" },
  { modelProperty: "order", cssProperty: "order", initial: "0" },
  { modelProperty: "direction", cssProperty: "flexDirection", initial: "row" },
  { modelProperty: "wrap", cssProperty: "flexWrap", initial: "nowrap" },
  { modelProperty: "grow", cssProperty: "flexGrow", initial: "0" },
  { modelProperty: "shrink", cssProperty: "flexShrink", initial: "1" },
  { modelProperty: "alignItems", cssProperty: "alignItems", initial: "normal" },
  { modelProperty: "justifyContent", cssProperty: "justifyContent", initial: "normal" },
  { modelProperty: "alignContent", cssProperty: "alignContent", initial: "normal" },
  { modelProperty: "alignSelf", cssProperty: "alignSelf", initial: "auto" },
  { modelProperty: "justifyItems", cssProperty: "justifyItems", initial: "normal" },
  { modelProperty: "justifySelf", cssProperty: "justifySelf", initial: "auto" },
  { modelProperty: "rowGap", cssProperty: "rowGap", initial: "normal", covers: ["gap"] },
  { modelProperty: "columnGap", cssProperty: "columnGap", initial: "normal", covers: ["gap"] },
  { modelProperty: "paddingTop", cssProperty: "paddingTop", initial: "0px" },
  { modelProperty: "paddingBottom", cssProperty: "paddingBottom", initial: "0px" },
  { modelProperty: "paddingStart", cssProperty: "paddingLeft", initial: "0px" },
  { modelProperty: "paddingEnd", cssProperty: "paddingRight", initial: "0px" },
  { modelProperty: "marginTop", cssProperty: "marginTop", initial: "0px" },
  { modelProperty: "marginBottom", cssProperty: "marginBottom", initial: "0px" },
  { modelProperty: "marginStart", cssProperty: "marginLeft", initial: "0px" },
  { modelProperty: "marginEnd", cssProperty: "marginRight", initial: "0px" },
  {
    modelProperty: "gridTemplateColumns",
    cssProperty: "gridTemplateColumns",
    initial: "none",
    covers: ["gridColumnMinimum"],
  },
  { modelProperty: "gridTemplateRows", cssProperty: "gridTemplateRows", initial: "none" },
  { modelProperty: "gridAutoFlow", cssProperty: "gridAutoFlow", initial: "row" },
  { modelProperty: "gridAutoColumns", cssProperty: "gridAutoColumns", initial: "auto" },
  { modelProperty: "gridAutoRows", cssProperty: "gridAutoRows", initial: "auto" },
  { modelProperty: "gridColumnStart", cssProperty: "gridColumnStart", initial: "auto" },
  { modelProperty: "gridRowStart", cssProperty: "gridRowStart", initial: "auto" },
  { modelProperty: "color", cssProperty: "color", initial: "rgb(0, 0, 0)", inherited: true },
  {
    modelProperty: "background",
    cssProperty: "backgroundColor",
    initial: ["transparent", "rgba(0, 0, 0, 0)"],
  },
  { modelProperty: "backgroundClip", cssProperty: "backgroundClip", initial: "border-box" },
  { modelProperty: "opacity", cssProperty: "opacity", initial: "1" },
  { modelProperty: "visibility", cssProperty: "visibility", initial: "visible", inherited: true },
  { modelProperty: "fontFamily", cssProperty: "fontFamily", inherited: true },
  { modelProperty: "fontSize", cssProperty: "fontSize", initial: "16px", inherited: true },
  {
    modelProperty: "fontWeight",
    cssProperty: "fontWeight",
    initial: ["400", "normal"],
    inherited: true,
  },
  { modelProperty: "fontStyle", cssProperty: "fontStyle", initial: "normal", inherited: true },
  { modelProperty: "lineHeight", cssProperty: "lineHeight", initial: "normal", inherited: true },
  {
    modelProperty: "letterSpacing",
    cssProperty: "letterSpacing",
    initial: "normal",
    inherited: true,
  },
  { modelProperty: "textAlign", cssProperty: "textAlign", initial: "start", inherited: true },
  { modelProperty: "textDecorationLine", cssProperty: "textDecorationLine", initial: "none" },
  {
    modelProperty: "borderCollapse",
    cssProperty: "borderCollapse",
    initial: "separate",
    inherited: true,
  },
  { modelProperty: "verticalAlign", cssProperty: "verticalAlign", initial: "baseline" },
  {
    modelProperty: "textTransform",
    cssProperty: "textTransform",
    initial: "none",
    inherited: true,
  },
  { modelProperty: "whiteSpace", cssProperty: "whiteSpace", initial: "normal", inherited: true },
  { modelProperty: "overflowX", cssProperty: "overflowX", initial: "visible" },
  { modelProperty: "overflowY", cssProperty: "overflowY", initial: "visible" },
  { modelProperty: "writingDirection", cssProperty: "direction", initial: "ltr", inherited: true },
  {
    modelProperty: "boxShadow",
    cssProperty: "boxShadow",
    initial: "none",
    covers: ["shadowX", "shadowY", "shadowBlur", "shadowSpread", "shadowColor"],
  },
  { modelProperty: "isolation", cssProperty: "isolation", initial: "auto" },
  { modelProperty: "appearance", cssProperty: "appearance", initial: "none" },
  ...side("border", "border", "0px", "borderWidth").map((entry) => ({
    ...entry,
    modelProperty: entry.modelProperty.replace("border", "border") + "Width",
    cssProperty: entry.cssProperty.replace("border", "border") + "Width",
  })),
  ...side("border", "border", "none", "borderStyle").map((entry) => ({
    ...entry,
    modelProperty: entry.modelProperty.replace("border", "border") + "Style",
    cssProperty: entry.cssProperty.replace("border", "border") + "Style",
  })),
  {
    modelProperty: "borderTopColor",
    cssProperty: "borderTopColor",
    covers: ["borderColor"],
    currentColorInitial: true,
  },
  {
    modelProperty: "borderRightColor",
    cssProperty: "borderRightColor",
    covers: ["borderColor"],
    currentColorInitial: true,
  },
  {
    modelProperty: "borderBottomColor",
    cssProperty: "borderBottomColor",
    covers: ["borderColor"],
    currentColorInitial: true,
  },
  {
    modelProperty: "borderLeftColor",
    cssProperty: "borderLeftColor",
    covers: ["borderColor"],
    currentColorInitial: true,
  },
  {
    modelProperty: "borderTopLeftRadius",
    cssProperty: "borderTopLeftRadius",
    initial: "0px",
    covers: ["borderRadius"],
  },
  {
    modelProperty: "borderTopRightRadius",
    cssProperty: "borderTopRightRadius",
    initial: "0px",
    covers: ["borderRadius"],
  },
  {
    modelProperty: "borderBottomRightRadius",
    cssProperty: "borderBottomRightRadius",
    initial: "0px",
    covers: ["borderRadius"],
  },
  {
    modelProperty: "borderBottomLeftRadius",
    cssProperty: "borderBottomLeftRadius",
    initial: "0px",
    covers: ["borderRadius"],
  },
];

function compact(value: string): string {
  return value.trim().toLowerCase().replace(/\s+/g, "");
}

function px(value: string): number | null {
  const match = /^(-?[\d.]+)px$/i.exec(value.trim());
  return match ? parseFloat(match[1]) : null;
}

function rgb(value: string): number[] | null {
  const match = /^rgba?\(([^)]*)\)$/i.exec(value.trim());
  if (!match) return null;
  const parts = match[1].split(/[\s,/]+/).filter(Boolean);
  if (parts.length < 3) return null;
  const channels = parts.slice(0, 3).map((part) => parseFloat(part));
  if (channels.some((part) => !Number.isFinite(part))) return null;
  return [...channels, parts[3] === undefined ? 1 : parseFloat(parts[3])];
}

export function cssValuesEqual(left: string, right: string): boolean {
  if (compact(left) === compact(right)) return true;
  const leftPx = px(left);
  const rightPx = px(right);
  if (leftPx !== null && rightPx !== null) return Math.abs(leftPx - rightPx) <= 0.51;
  const normalizeSpecial = (value: string) =>
    compact(value) === "transparent" ? "rgba(0,0,0,0)" : value.trim().toLowerCase();
  const leftColor = rgb(normalizeSpecial(left));
  const rightColor = rgb(normalizeSpecial(right));
  if (leftColor && rightColor) {
    return (
      Math.abs(leftColor[0] - rightColor[0]) <= 1 &&
      Math.abs(leftColor[1] - rightColor[1]) <= 1 &&
      Math.abs(leftColor[2] - rightColor[2]) <= 1 &&
      Math.abs(leftColor[3] - rightColor[3]) <= 0.02
    );
  }
  if (
    (compact(left) === "normal" && compact(right) === "400") ||
    (compact(left) === "400" && compact(right) === "normal")
  )
    return true;
  return false;
}

export function declarationCovers(
  activeProperties: ReadonlySet<string>,
  entry: MissingAuditProperty,
): boolean {
  return [entry.modelProperty, ...(entry.covers ?? [])].some((property) =>
    activeProperties.has(property),
  );
}

export function isDefaultComputedValue(
  entry: MissingAuditProperty,
  value: string,
  inheritedParentValue: string | undefined,
  elementColor: string | undefined,
): boolean {
  if (entry.inherited && inheritedParentValue !== undefined && inheritedParentValue !== "") {
    return cssValuesEqual(value, inheritedParentValue);
  }
  if (entry.currentColorInitial) {
    return elementColor !== undefined && elementColor !== "" && cssValuesEqual(value, elementColor);
  }
  const initial = Array.isArray(entry.initial)
    ? entry.initial
    : entry.initial
      ? [entry.initial]
      : [];
  return initial.some((candidate) => cssValuesEqual(value, candidate));
}
