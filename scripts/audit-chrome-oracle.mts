#!/usr/bin/env node
// Compare resolved expanded-model style values with a Chrome computed-style dump.
// Usage:
//   node scripts/audit-chrome-oracle.mts --model expanded.json --component COMPONENT \
//     --chrome chrome.json [--out report.json] [--alignment identity|order] [--fail-on-wrong]
// The default `identity` alignment pairs elements by stable evidence (tag, id,
// classes, attributes, text, depth, and static-document xpath) and reports pairing
// quality. `--alignment order` keeps the historical document-order pairing for
// comparison. Rows with outcome `missing` name audited properties for which Chrome
// has a non-default computed value while the expanded model has no active declaration.
// Missing rows with a matching built-CSS rule for that property are reported separately
// as `dropped`: extraction or candidate attachment lost a rule that should have competed.
import { readFileSync, writeFileSync } from "node:fs";
import {
  alignElements,
  bodySubtreeElements,
  chromeAlignmentElements,
  chromeParentMap,
  collectModelElements,
  literalValue,
  modelAlignmentElements,
  unverifiedExecutionScreen,
} from "./oracle-alignment.mts";
import {
  declarationCovers,
  isDefaultComputedValue,
  missingAuditProperties,
} from "./oracle-missing.mts";
import {
  componentHasElementDeterminismMarkers,
  inspectChromeReferenceDeterminism,
  legacyRowDeterminismExclusion,
} from "./chrome-reference-determinism.mts";
import {
  comparisonProvenance,
  provenanceSummary,
  provenanceUsage,
  type ProvenanceArgs,
} from "./oracle-provenance.mts";

type Json = Record<string, any>;

type Args = ProvenanceArgs & {
  model?: string;
  component?: string;
  chrome?: string;
  out?: string;
  failOnWrong: boolean;
  alignment?: "identity" | "order";
};

function args(argv: string[]): Args {
  const out: Args = { failOnWrong: false };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--fail-on-wrong") out.failOnWrong = true;
    else if (arg === "--alignment") out.alignment = argv[++i] as "identity" | "order";
    else if (arg.startsWith("--")) {
      const key = arg.slice(2) as "model" | "component" | "chrome" | "out";
      out[key] = argv[++i];
    }
  }
  return out;
}

function readJson(path: string): Json {
  return JSON.parse(readFileSync(path, "utf8"));
}

function pxLength(
  value: Json,
  rootFontSize: number,
  fontSize: number | null = null,
  percentUsesFontSize = false,
): number | null {
  if (value.kind !== "length") return null;
  if (value.unit === "px" || value.unit === "pt" || value.unit === "dp") return value.value;
  if (value.unit === "rem") return value.value * rootFontSize;
  if (value.unit === "em") return fontSize === null ? null : value.value * fontSize;
  if (value.unit === "percent" && percentUsesFontSize) {
    return fontSize === null ? null : (value.value * fontSize) / 100;
  }
  return null;
}

function rgbDistance(a: number[], b: number[]): number {
  return Math.max(
    Math.abs(a[0] - b[0]),
    Math.abs(a[1] - b[1]),
    Math.abs(a[2] - b[2]),
    Math.abs((a[3] ?? 1) - (b[3] ?? 1)) * 255,
  );
}

function hexColor(text: string): number[] | null {
  const hex = text.trim().replace(/^#/, "");
  if (!/^[0-9a-fA-F]{3,8}$/.test(hex)) return null;
  const full = hex.length <= 4 ? [...hex].map((c) => c + c).join("") : hex;
  if (full.length !== 6 && full.length !== 8) return null;
  const channels = [0, 2, 4].map((at) => parseInt(full.slice(at, at + 2), 16));
  channels.push(full.length === 8 ? parseInt(full.slice(6, 8), 16) : 255);
  return channels.map((v) => v / 255);
}

function rgbColor(text: string): number[] | null {
  const match = /^rgba?\(([^)]*)\)$/i.exec(text.trim());
  if (!match) return null;
  const parts = match[1].split(/[\s,/]+/).filter(Boolean);
  if (parts.length < 3) return null;
  const channel = (part: string, scale: number) => {
    const value = part.endsWith("%") ? (parseFloat(part) * scale) / 100 : parseFloat(part);
    return Number.isFinite(value) ? value / scale : null;
  };
  const rgb = parts.slice(0, 3).map((part) => channel(part, 255));
  if (rgb.some((v) => v === null)) return null;
  return [...(rgb as number[]), parts[3] === undefined ? 1 : parseFloat(parts[3])];
}

function oklchColor(text: string): number[] | null {
  const match = /^oklch\(\s*([\d.]+)\s+([\d.]+)\s+([\d.]+)(?:\s*\/\s*([\d.%]+))?\s*\)$/i.exec(
    text.trim(),
  );
  if (!match) return null;
  const lightness = parseFloat(match[1]);
  const chroma = parseFloat(match[2]);
  const hue = (parseFloat(match[3]) * Math.PI) / 180;
  const alpha =
    match[4] === undefined
      ? 1
      : match[4].endsWith("%")
        ? parseFloat(match[4]) / 100
        : parseFloat(match[4]);
  const a = chroma * Math.cos(hue);
  const b = chroma * Math.sin(hue);
  const l_ = lightness + 0.3963377774 * a + 0.2158037573 * b;
  const m_ = lightness - 0.1055613458 * a - 0.0638541729 * b;
  const s_ = lightness - 0.0894841775 * a - 1.291485548 * b;
  const l = l_ ** 3;
  const m = m_ ** 3;
  const s = s_ ** 3;
  const linear = [
    +4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
  ];
  const encode = (value: number) => {
    const sign = value < 0 ? -1 : 1;
    const abs = Math.abs(value);
    const encoded = abs > 0.0031308 ? 1.055 * abs ** (1 / 2.4) - 0.055 : 12.92 * abs;
    return Math.min(1, Math.max(0, sign * encoded));
  };
  return [...linear.map(encode), alpha];
}

function oklabColor(text: string): number[] | null {
  const match = /^oklab\(\s*([\d.]+)\s+(-?[\d.]+)\s+(-?[\d.]+)(?:\s*\/\s*([\d.%]+))?\s*\)$/i.exec(
    text.trim(),
  );
  if (!match) return null;
  const lightness = parseFloat(match[1]);
  const a = parseFloat(match[2]);
  const b = parseFloat(match[3]);
  const alpha =
    match[4] === undefined
      ? 1
      : match[4].endsWith("%")
        ? parseFloat(match[4]) / 100
        : parseFloat(match[4]);
  const l_ = lightness + 0.3963377774 * a + 0.2158037573 * b;
  const m_ = lightness - 0.1055613458 * a - 0.0638541729 * b;
  const s_ = lightness - 0.0894841775 * a - 1.291485548 * b;
  const l = l_ ** 3;
  const m = m_ ** 3;
  const s = s_ ** 3;
  const linear = [
    +4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
  ];
  const encode = (value: number) => {
    const sign = value < 0 ? -1 : 1;
    const abs = Math.abs(value);
    const encoded = abs > 0.0031308 ? 1.055 * abs ** (1 / 2.4) - 0.055 : 12.92 * abs;
    return Math.min(1, Math.max(0, sign * encoded));
  };
  return [...linear.map(encode), alpha];
}

function cssColorChannels(text: string): number[] | null {
  const match = /^color\(srgb\s+([\d.]+)\s+([\d.]+)\s+([\d.]+)(?:\s*\/\s*([\d.%]+))?\)$/i.exec(
    text.trim(),
  );
  if (!match) return null;
  return [
    parseFloat(match[1]),
    parseFloat(match[2]),
    parseFloat(match[3]),
    match[4] === undefined
      ? 1
      : match[4].endsWith("%")
        ? parseFloat(match[4]) / 100
        : parseFloat(match[4]),
  ];
}

function colorChannels(text: string): number[] | null {
  return (
    hexColor(text) ??
    rgbColor(text) ??
    cssColorChannels(text) ??
    oklchColor(text) ??
    oklabColor(text)
  );
}

function valueText(
  value: Json,
  rootFontSize: number,
  fontSize: number | null = null,
  percentUsesFontSize = false,
): string | null {
  if (value.kind === "keyword") return value.value;
  if (value.kind === "color") return value.value;
  if (value.kind === "number") return String(value.value);
  if (value.kind === "length") {
    const px = pxLength(value, rootFontSize, fontSize, percentUsesFontSize);
    return px === null ? null : `${px}px`;
  }
  return null;
}

const propertyMap: Record<string, string> = {
  background: "backgroundColor",
  direction: "flexDirection",
  paddingStart: "paddingLeft",
  paddingEnd: "paddingRight",
  marginStart: "marginLeft",
  marginEnd: "marginRight",
};
const usedValueOnly = new Set([
  "display",
  "width",
  "height",
  "minWidth",
  "minHeight",
  "maxWidth",
  "maxHeight",
  "top",
  "right",
  "bottom",
  "left",
  "marginTop",
  "marginBottom",
  "marginStart",
  "marginEnd",
  "flexBasis",
  "dotRadius",
  "tileWidth",
  "tileHeight",
]);
function conditionApplies(
  when: Json | undefined,
  scheme: string | undefined,
  width: number | undefined,
  rootFontSize: number,
): boolean {
  if (!when) return true;
  if (when.interaction || when.expr || when.equals) return false;
  if (when.colorScheme && when.colorScheme !== scheme) return false;
  const bound = (length: Json | undefined) => {
    if (!length) return null;
    if (length.unit === "px") return length.value;
    if (length.unit === "rem" || length.unit === "em") return length.value * rootFontSize;
    return null;
  };
  const min = bound(when.minWidth);
  const max = bound(when.maxWidth);
  if (when.minWidth && min === null) return false;
  if (when.maxWidth && max === null) return false;
  if (min !== null && width !== undefined && width < min) return false;
  if (max !== null && width !== undefined && width > max) return false;
  return true;
}

// A shorthand row is redundant when every longhand it decomposes into is active:
// those longhands are audited independently, so dropping the duplicate unresolved
// shorthand cannot hide a wrong or missing longhand value. If any longhand is absent,
// keep the shorthand row because it is the only remaining evidence for that axis.
const redundantUnresolvedShorthands: Record<string, string[]> = {
  borderColor: ["borderTopColor", "borderRightColor", "borderBottomColor", "borderLeftColor"],
  borderStyle: ["borderTopStyle", "borderRightStyle", "borderBottomStyle", "borderLeftStyle"],
  borderWidth: ["borderTopWidth", "borderRightWidth", "borderBottomWidth", "borderLeftWidth"],
  gap: ["rowGap", "columnGap"],
  inset: ["top", "right", "bottom", "left"],
  margin: ["marginTop", "marginRight", "marginBottom", "marginLeft"],
  overflow: ["overflowX", "overflowY"],
  padding: ["paddingTop", "paddingRight", "paddingBottom", "paddingLeft"],
};

function redundantUnresolvedShorthand(declaration: Json, activeProperties: Set<string>): boolean {
  if (declaration.value?.kind !== "unresolved") return false;
  const longhands = redundantUnresolvedShorthands[declaration.property];
  return longhands !== undefined && longhands.every((property) => activeProperties.has(property));
}

function effectiveStyles(
  element: Json,
  scheme: string | undefined,
  width: number | undefined,
  rootFontSize: number,
): Map<string, Json> {
  const out = new Map<string, Json>();
  for (const declaration of element.style ?? []) {
    if (!conditionApplies(declaration.when, scheme, width, rootFontSize)) continue;
    out.set(declaration.property, declaration);
  }
  return out;
}

const fontRelativePercentProperties = new Set(["fontSize", "lineHeight", "letterSpacing"]);

// HTML user-agent stylesheet rules that set font-size (directly, or through the generic
// monospace family's smaller default size). The model leaves these to the browser, so an
// element with no font-size declaration of its own has a font size the audit cannot derive.
const userAgentFontSizeTags = new Set([
  "big",
  "button",
  "code",
  "h1",
  "h2",
  "h3",
  "h4",
  "h5",
  "h6",
  "input",
  "kbd",
  "pre",
  "samp",
  "select",
  "small",
  "sub",
  "sup",
  "textarea",
  "tt",
]);

type FontSizeState = { specified: number; computed: number };

function fontSizeEvidenceState(declaration: Json | undefined): FontSizeState | null {
  const evidence = declaration?.fontSizeEvidence;
  if (evidence && Number.isFinite(evidence.specifiedPx) && Number.isFinite(evidence.computedPx)) {
    return { specified: evidence.specifiedPx, computed: evidence.computedPx };
  }
  return null;
}

function fontSizeState(
  element: Json | undefined | null,
  scheme: string | undefined,
  width: number | undefined,
  rootFontSize: number,
  cache: WeakMap<Json, FontSizeState | null>,
): FontSizeState | null {
  if (!element) return { specified: rootFontSize, computed: rootFontSize };
  const cached = cache.get(element);
  if (cached !== undefined) return cached;
  // The root element's relative font size resolves against the initial `medium` size.
  const isDocumentRoot = !element.__parent && String(element.tag ?? "").toLowerCase() === "html";
  const parentState = isDocumentRoot
    ? { specified: 16, computed: 16 }
    : fontSizeState(element.__parent, scheme, width, rootFontSize, cache);
  const styles = effectiveStyles(element, scheme, width, rootFontSize);
  const declaration = styles.get("fontSize");
  let result: FontSizeState | null;
  const evidence = fontSizeEvidenceState(declaration);
  if (evidence) {
    result = evidence;
  } else if (!declaration) {
    result = userAgentFontSizeTags.has(String(element.tag ?? "").toLowerCase())
      ? null
      : parentState;
  } else {
    const value = declaration.value;
    if (value.kind === "unresolved") {
      result = null;
    } else if (value.kind === "keyword" && (value.value === "inherit" || value.value === "unset")) {
      result = parentState;
    } else if (value.kind === "keyword" && value.value === "initial") {
      result = { specified: 16, computed: 16 };
    } else {
      const px = parentState ? pxLength(value, rootFontSize, parentState.specified, true) : null;
      result = px === null ? null : { specified: px, computed: px };
    }
  }
  cache.set(element, result);
  return result;
}

function computedFontSizePx(
  element: Json | undefined | null,
  scheme: string | undefined,
  width: number | undefined,
  rootFontSize: number,
  cache: WeakMap<Json, FontSizeState | null>,
): number | null {
  return fontSizeState(element, scheme, width, rootFontSize, cache)?.computed ?? null;
}

function specifiedFontSizePx(
  element: Json | undefined | null,
  scheme: string | undefined,
  width: number | undefined,
  rootFontSize: number,
  cache: WeakMap<Json, FontSizeState | null>,
): number | null {
  return fontSizeState(element, scheme, width, rootFontSize, cache)?.specified ?? null;
}

function comparableValue(
  declaration: Json,
  element: Json,
  styles: Map<string, Json>,
  rootFontSize: number,
  scheme: string | undefined,
  width: number | undefined,
  fontSizeCache: WeakMap<Json, FontSizeState | null>,
): { value: string | null; unresolved: boolean; comparable: boolean; note?: string } {
  const value = declaration.value;
  if (declaration.property === "fontSize") {
    const evidence = fontSizeEvidenceState(declaration);
    if (evidence) {
      return {
        value: `${evidence.computed}px`,
        unresolved: false,
        comparable: true,
      };
    }
  }
  if (value.kind === "unresolved") return { value: null, unresolved: true, comparable: false };
  if (declaration.property === "fillLayers" && value.kind === "fillLayers") {
    const pattern = fillAuditValue(value, rootFontSize);
    return pattern === null
      ? { value: null, unresolved: false, comparable: false, note: "unsupported fill layer" }
      : { value: pattern, unresolved: false, comparable: true };
  }
  if (usedValueOnly.has(declaration.property))
    return { value: null, unresolved: false, comparable: false, note: "used value" };
  const percentUsesFontSize = fontRelativePercentProperties.has(declaration.property);
  if (value.kind === "length" && value.unit === "percent" && !percentUsesFontSize)
    return { value: null, unresolved: false, comparable: false, note: "percent" };
  const referenceFontSize =
    declaration.property === "fontSize"
      ? specifiedFontSizePx(element.__parent, scheme, width, rootFontSize, fontSizeCache)
      : declaration.property === "lineHeight" && value.kind === "length" && value.unit === "percent"
        ? computedFontSizePx(element, scheme, width, rootFontSize, fontSizeCache)
        : specifiedFontSizePx(element, scheme, width, rootFontSize, fontSizeCache);
  if (value.kind === "keyword" && value.value === "inherit") {
    let parent = element.__parent;
    while (parent) {
      const inheritedDeclaration = (parent.style ?? [])
        .filter((item: Json) => item.property === declaration.property)
        .at(-1);
      if (
        inheritedDeclaration &&
        inheritedDeclaration.value.kind !== "unresolved" &&
        !(
          inheritedDeclaration.value.kind === "keyword" &&
          inheritedDeclaration.value.value === "inherit"
        )
      ) {
        const inheritedFontSize =
          declaration.property === "fontSize"
            ? specifiedFontSizePx(parent.__parent, scheme, width, rootFontSize, fontSizeCache)
            : specifiedFontSizePx(parent, scheme, width, rootFontSize, fontSizeCache);
        return {
          value: valueText(
            inheritedDeclaration.value,
            rootFontSize,
            inheritedFontSize,
            percentUsesFontSize,
          ),
          unresolved: false,
          comparable: true,
          note: "inherit through parent",
        };
      }
      parent = parent.__parent;
    }
    return {
      value: null,
      unresolved: false,
      comparable: false,
      note: "inherit without a proven parent value",
    };
  }
  if (declaration.property === "lineHeight" && value.kind === "number") {
    const fontPx = computedFontSizePx(element, scheme, width, rootFontSize, fontSizeCache);
    if (fontPx !== null) {
      return { value: `${value.value * fontPx}px`, unresolved: false, comparable: true };
    }
    return {
      value: null,
      unresolved: false,
      comparable: false,
      note: "unitless line-height without font size",
    };
  }
  if (
    declaration.property.startsWith("border") &&
    declaration.property.endsWith("Radius") &&
    value.kind === "length" &&
    pxLength(value, rootFontSize, referenceFontSize, false) !== null &&
    (pxLength(value, rootFontSize, referenceFontSize, false) ?? 0) > 1000000
  ) {
    return {
      value: null,
      unresolved: false,
      comparable: false,
      note: "browser-clamped circular radius",
    };
  }
  return {
    value: valueText(value, rootFontSize, referenceFontSize, percentUsesFontSize),
    unresolved: false,
    comparable: true,
  };
}

function splitTopLevel(text: string, separator: string): string[] {
  const out: string[] = [];
  let depth = 0;
  let start = 0;
  for (let i = 0; i < text.length; i += 1) {
    const c = text[i];
    if (c === "(") depth += 1;
    else if (c === ")") depth = Math.max(0, depth - 1);
    else if (c === separator && depth === 0) {
      out.push(text.slice(start, i).trim());
      start = i + 1;
    }
  }
  out.push(text.slice(start).trim());
  return out.filter(Boolean);
}

type ShadowLayer = {
  inset: boolean;
  lengths: number[];
  color: number[] | null;
};

function shadowLayer(text: string): ShadowLayer | null {
  const colorMatch = /(?:rgba?|oklab|oklch|color)\([^()]*\)|#[0-9a-fA-F]{3,8}\b/i.exec(text);
  const color = colorMatch ? colorChannels(colorMatch[0]) : null;
  const withoutColor = colorMatch ? text.replace(colorMatch[0], " ") : text;
  const lengths = [...withoutColor.matchAll(/(^|\s)(-?[\d.]+)px\b/g)].map((match) =>
    parseFloat(match[2]),
  );
  if (lengths.length < 2 || lengths.length > 4) return null;
  while (lengths.length < 4) lengths.push(0);
  return {
    inset: /\binset\b/i.test(withoutColor),
    lengths,
    color,
  };
}

function boxShadowComparable(expected: string, actual: string): boolean | null {
  if (!/\dpx\b/.test(expected) || !/\dpx\b/.test(actual)) return null;
  const expectedLayers = splitTopLevel(expected, ",").map(shadowLayer);
  const actualLayers = splitTopLevel(actual, ",").map(shadowLayer);
  if (
    expectedLayers.some((layer) => layer === null) ||
    actualLayers.some((layer) => layer === null)
  )
    return null;
  if (expectedLayers.length !== actualLayers.length) return false;
  return expectedLayers.every((expectedLayer, index) => {
    const actualLayer = actualLayers[index];
    if (!expectedLayer || !actualLayer) return false;
    if (expectedLayer.inset !== actualLayer.inset) return false;
    if (expectedLayer.lengths.length !== actualLayer.lengths.length) return false;
    if (
      expectedLayer.lengths.some(
        (length, lengthIndex) => Math.abs(length - actualLayer.lengths[lengthIndex]) > 0.51,
      )
    )
      return false;
    if (expectedLayer.color && actualLayer.color)
      return rgbDistance(expectedLayer.color, actualLayer.color) <= 2.5;
    return (expectedLayer.color === null) === (actualLayer.color === null);
  });
}

function auditNumber(value: number): string {
  return String(Math.round(value * 1000) / 1000);
}

function auditAlpha(value: number): string {
  return String(Math.round(value * 100) / 100);
}

function auditColorCss(text: string): string | null {
  const channels = colorChannels(text);
  if (!channels) return null;
  const [r, g, b] = channels.map((channel) => Math.round(channel * 255));
  const alpha = channels[3] ?? 1;
  if (alpha >= 0.999) return `rgb(${r}, ${g}, ${b})`;
  return `rgba(${r}, ${g}, ${b}, ${auditAlpha(alpha)})`;
}

function fillAuditLength(length: Json | undefined, rootFontSize: number): string | null {
  if (!length) return null;
  if (length.unit === "percent") return `${auditNumber(length.value)}%`;
  const px = pxLength({ kind: "length", ...length }, rootFontSize);
  return px === null ? null : `${auditNumber(px)}px`;
}

function fillAuditAxis(axis: Json | undefined, rootFontSize: number): string {
  if (!axis) return "0%";
  const alignment = `${auditNumber((axis.alignment ?? 0) * 100)}%`;
  const offset = fillAuditLength(axis.offset, rootFontSize);
  return offset ? `calc(${alignment} + ${offset})` : alignment;
}

function fillAuditPosition(position: Json | undefined, rootFontSize: number): string {
  return `${fillAuditAxis(position?.x, rootFontSize)} ${fillAuditAxis(position?.y, rootFontSize)}`;
}

function fillAuditStop(stop: Json, rootFontSize: number): string | null {
  const color = auditColorCss(String(stop.color ?? ""));
  if (!color) return null;
  const positions = [stop.start, stop.end]
    .map((position) => fillAuditLength(position, rootFontSize))
    .filter((position): position is string => position !== null);
  return [color, ...positions].join(" ");
}

function fillAuditPaint(paint: Json, rootFontSize: number): string | null {
  const stops = (paint.stops ?? [])
    .map((stop: Json) => fillAuditStop(stop, rootFontSize))
    .filter((stop: string | null): stop is string => stop !== null);
  if ((paint.stops ?? []).length !== stops.length) return null;
  const center = fillAuditPosition(paint.center, rootFontSize);
  switch (paint.kind) {
    case "solid": {
      const color = auditColorCss(String(paint.color ?? ""));
      return color ? `linear-gradient(${color}, ${color})` : null;
    }
    case "linearGradient": {
      const angle = Number(paint.angle ?? 180);
      const prefix = Math.abs(angle - 180) < 0.001 ? "" : `${auditNumber(angle)}deg, `;
      return `${paint.repeating ? "repeating-linear-gradient" : "linear-gradient"}(${prefix}${stops.join(", ")})`;
    }
    case "radialGradient": {
      const shape = String(paint.shape ?? "ellipse");
      const extent = String(paint.extent ?? "farthestCorner").replace(
        /[A-Z]/g,
        (letter) => `-${letter.toLowerCase()}`,
      );
      const defaultCenter =
        Math.abs((paint.center?.x?.alignment ?? 0.5) - 0.5) < 0.001 &&
        Math.abs((paint.center?.y?.alignment ?? 0.5) - 0.5) < 0.001 &&
        !paint.center?.x?.offset &&
        !paint.center?.y?.offset;
      const prefix =
        shape === "ellipse" && extent === "farthest-corner" && defaultCenter
          ? ""
          : `${shape} ${extent} at ${center}, `;
      return `${paint.repeating ? "repeating-radial-gradient" : "radial-gradient"}(${prefix}${stops.join(", ")})`;
    }
    case "conicGradient":
      return `${paint.repeating ? "repeating-conic-gradient" : "conic-gradient"}(from ${auditNumber(Number(paint.fromAngle ?? 0))}deg at ${center}, ${stops.join(", ")})`;
    case "image":
      return paint.reference?.kind === "external" ? `url("${paint.reference.url}")` : null;
    default:
      return null;
  }
}

function fillAuditSize(size: Json | undefined, rootFontSize: number): string | null {
  if (!size || size.kind === "auto") return "auto";
  if (size.kind === "cover" || size.kind === "contain") return size.kind;
  if (size.kind !== "explicit") return null;
  const width = size.width ? fillAuditLength(size.width, rootFontSize) : "auto";
  const height = size.height ? fillAuditLength(size.height, rootFontSize) : "auto";
  return width && height ? `${width} ${height}` : null;
}

function fillAuditValue(value: Json, rootFontSize: number): string | null {
  if (value.kind !== "fillLayers" || !Array.isArray(value.layers)) return null;
  const layers = [...value.layers].reverse();
  const images: string[] = [];
  const sizes: string[] = [];
  for (const layer of layers) {
    const image = fillAuditPaint(layer.paint ?? {}, rootFontSize);
    const size = fillAuditSize(layer.size, rootFontSize);
    if (!image || !size) return null;
    images.push(image);
    sizes.push(size);
  }
  return `${images.length ? images.join(", ") : "none"}\n${sizes.join(", ") || "auto"}`;
}

function normalizeBackgroundPattern(text: string): string {
  return text
    .replace(/rgba?\(([^)]*)\)/gi, (_, body: string) => {
      const parts = body.split(",").map((part) => part.trim());
      const numbers = parts.map((part, index) => {
        const value = parseFloat(part);
        if (!Number.isFinite(value)) return part;
        return index === 3 ? auditAlpha(value) : String(Math.round(value));
      });
      return `${parts.length > 3 ? "rgba" : "rgb"}(${numbers.join(",")})`;
    })
    .replace(/\s+/g, "")
    .toLowerCase();
}

function backgroundPatternComparable(expected: string, actual: string): boolean {
  // With no image layers there is nothing to size, so a computed background-size
  // has no rendered effect. Compare only the image list then, matching the
  // missing-layer check that ignores a Chrome `none` image.
  const [expectedImages] = expected.split("\n");
  const [actualImages] = actual.split("\n");
  if (
    normalizeBackgroundPattern(expectedImages ?? "") === "none" &&
    normalizeBackgroundPattern(actualImages ?? "") === "none"
  )
    return true;
  return normalizeBackgroundPattern(expected) === normalizeBackgroundPattern(actual);
}

function fontFamilyList(text: string): string[] | null {
  if (!text.includes(",")) return null;
  const parts: string[] = [];
  let current = "";
  let quote: string | null = null;
  for (const char of text) {
    if (quote) {
      current += char;
      if (char === quote) quote = null;
    } else if (char === '"' || char === "'") {
      quote = char;
      current += char;
    } else if (char === ",") {
      parts.push(current);
      current = "";
    } else {
      current += char;
    }
  }
  parts.push(current);
  const seen = new Set<string>();
  const families: string[] = [];
  for (const part of parts) {
    let family = part.trim().replace(/\s+/g, " ").toLowerCase();
    if (
      (family.startsWith('"') && family.endsWith('"')) ||
      (family.startsWith("'") && family.endsWith("'"))
    ) {
      family = family.slice(1, -1);
    }
    // BlinkMacSystemFont is Chromium's legacy alias for system-ui. Chrome also
    // serializes that alias as a quoted family, while the authored alias may be
    // unquoted; compare the selected family rather than serialization trivia.
    if (family === "blinkmacsystemfont") family = "system-ui";
    if (!seen.has(family)) {
      seen.add(family);
      families.push(family);
    }
  }
  return families;
}

function cssFontFamilyNames(text: string): string[] {
  const seen = new Set<string>();
  const out: string[] = [];
  for (const part of splitTopLevel(text, ",")) {
    let family = part.trim().replace(/\s+/g, " ").toLowerCase();
    if (
      (family.startsWith('"') && family.endsWith('"')) ||
      (family.startsWith("'") && family.endsWith("'"))
    ) {
      family = family.slice(1, -1);
    }
    if (family === "blinkmacsystemfont") family = "system-ui";
    if (family && !seen.has(family)) {
      seen.add(family);
      out.push(family);
    }
  }
  return out;
}

function unprovenScreenFontFamilies(model: Json): Set<string> {
  const out = new Set<string>();
  for (const face of model.documentStyle?.fontFaces ?? []) {
    const status = face.screenEvidence?.status;
    if (status === "applies" || status === "does-not-apply") continue;
    if (typeof face.family === "string")
      out.add(face.family.trim().replace(/\s+/g, " ").toLowerCase());
  }
  return out;
}

function fontFamilyDependsOnUnproven(value: Json, unproven: Set<string>): string[] {
  if (value?.kind !== "keyword" || typeof value.value !== "string") return [];
  return cssFontFamilyNames(value.value).filter((family) => unproven.has(family));
}

function fontFamilyComparable(expected: string, actual: string): boolean | null {
  const expectedFamilies = fontFamilyList(expected);
  const actualFamilies = fontFamilyList(actual);
  if (expectedFamilies === null || actualFamilies === null) return null;
  return expectedFamilies.join("\n") === actualFamilies.join("\n");
}

function chromeComparable(
  expected: string | null,
  actual: string | undefined,
  property?: string,
): boolean | null {
  if (expected === null || actual === undefined) return null;
  if (property === "fontFamily") {
    const fontFamily = fontFamilyComparable(expected, actual);
    if (fontFamily !== null) return fontFamily;
  }
  if (expected.includes("\n")) return backgroundPatternComparable(expected, actual);
  const expectedColor = colorChannels(expected);
  const actualColor = colorChannels(actual);
  if (expectedColor && actualColor) return rgbDistance(expectedColor, actualColor) <= 2.5;
  const shadow = boxShadowComparable(expected, actual);
  if (shadow !== null) return shadow;
  // Chromium serializes a computed letter-spacing of zero as `normal`, whether the
  // declaration was `normal`, `0` or `0px`, so a zero model length matches it and any
  // other length does not.
  if (property === "letterSpacing" && actual === "normal") {
    const zero = /^(-?[\d.]+)px$/.exec(expected);
    if (zero) return parseFloat(zero[1]) === 0;
  }
  const number = /^(-?[\d.]+)px$/.exec(expected);
  if (number && /^(-?[\d.]+)px$/.test(actual)) {
    return Math.abs(parseFloat(number[1]) - parseFloat(actual)) <= 0.51;
  }
  const keyword = (value: string) =>
    value
      .replace(/[\s"']/g, "")
      .replace(/-([a-z])/g, (_, letter: string) => letter.toUpperCase())
      .replace(/^flow/, "")
      .toLowerCase();
  // CSS coordinating list properties repeat their list to match the number of layers, which
  // background-image sets (so it is not one of them). A single model value is therefore
  // equivalent to a computed list made only of that value.
  const repeatableListProperties = new Set([
    "backgroundAttachment",
    "backgroundBlendMode",
    "backgroundClip",
    "backgroundOrigin",
    "backgroundPosition",
    "backgroundRepeat",
    "backgroundSize",
  ]);
  if (property && repeatableListProperties.has(property)) {
    const actualLayers = splitTopLevel(actual, ",");
    if (
      actualLayers.length > 1 &&
      actualLayers.every((layer) => keyword(layer) === keyword(expected))
    ) {
      return true;
    }
  }
  return keyword(expected) === keyword(actual);
}

function modelClasses(element: Json): { yes: Set<string>; uncertain: boolean } {
  const evidence = element.classEvidence;
  if (evidence) {
    return {
      yes: new Set(
        (evidence.classes ?? [])
          .filter((fact: Json) => fact.presence === "present")
          .map((fact: Json) => fact.name),
      ),
      uncertain:
        evidence.closed === false ||
        (evidence.classes ?? []).some((fact: Json) => fact.presence === "maybe"),
    };
  }
  const expr = element.props?.className ?? element.props?.class;
  const value = literalValue(expr);
  if (typeof value === "string") {
    return {
      yes: new Set(value.split(/\s+/).filter(Boolean)),
      uncertain: false,
    };
  }
  return { yes: new Set(), uncertain: expr !== undefined };
}

// Observed form-control IDL state fields and the executed-model props that carry them.
const CONTROL_STATE_FIELDS: Array<[string, string]> = [
  ["value", "data-dui-control-value"],
  ["checked", "data-dui-control-checked"],
  ["indeterminate", "data-dui-control-indeterminate"],
  ["selected", "data-dui-control-selected"],
  ["selectedIndex", "data-dui-control-selected-index"],
];

function modelAttributes(element: Json): { attrs: Map<string, string>; unknown: Set<string> } {
  const attrs = new Map<string, string>();
  const unknown = new Set<string>();
  for (const [rawName, expr] of Object.entries(element.props ?? {})) {
    if (
      rawName === "children" ||
      rawName === "key" ||
      rawName === "ref" ||
      rawName === "style" ||
      rawName.startsWith("on") ||
      rawName.startsWith("...")
    )
      continue;
    const name = (
      rawName === "className" ? "class" : rawName === "htmlFor" ? "for" : rawName
    ).toLowerCase();
    const value = literalValue(expr);
    if (typeof value === "string") attrs.set(name, value);
    else if (typeof value === "number" || typeof value === "boolean")
      attrs.set(name, String(value));
    else unknown.add(name);
  }
  return { attrs, unknown };
}

function elementSiblings(element: Json): Json[] {
  return (element.__parent?.children ?? []).filter(
    (child: Json) =>
      child.kind === "element" || (typeof child.tag === "string" && Array.isArray(child.style)),
  );
}

function elementIndex(element: Json): number {
  return elementSiblings(element).indexOf(element);
}

function matchAttributeSelector(selector: Json, element: Json): boolean {
  const { attrs, unknown } = modelAttributes(element);
  const name = String(selector.name ?? "").toLowerCase();
  const actual = attrs.get(name);
  if (actual === undefined) {
    if (selector.operator === undefined && unknown.has(name)) return false;
    return false;
  }
  if (selector.operator === undefined) return true;
  const expectedRaw = String(selector.value ?? "");
  const left = selector.caseInsensitive ? actual.toLowerCase() : actual;
  const expected = selector.caseInsensitive ? expectedRaw.toLowerCase() : expectedRaw;
  switch (selector.operator) {
    case "equals":
      return left === expected;
    case "includes":
      return left.split(/\s+/).includes(expected);
    case "dash-match":
      return left === expected || left.startsWith(`${expected}-`);
    case "prefix":
      return expected !== "" && left.startsWith(expected);
    case "suffix":
      return expected !== "" && left.endsWith(expected);
    case "substring":
      return expected !== "" && left.includes(expected);
    default:
      return false;
  }
}

const HTML_NAMESPACE = "http://www.w3.org/1999/xhtml";
const SVG_NAMESPACE = "http://www.w3.org/2000/svg";

// HTML tree construction: `svg` opens the SVG namespace and `foreignObject` returns to HTML.
// dui does not model MathML, so an element inside `math` is never proven HTML.
function modelElementNamespace(element: Json): string | null {
  for (let cur: Json | null | undefined = element; cur; cur = cur.__parent) {
    const tag = String(cur.tag ?? "").toLowerCase();
    if (cur !== element && tag === "foreignobject") return HTML_NAMESPACE;
    if (tag === "svg") return SVG_NAMESPACE;
    if (tag === "math") return null;
  }
  return HTML_NAMESPACE;
}

function matchCompoundSelector(compound: Json, element: Json): boolean {
  if ((compound.pseudoClasses ?? []).some((pseudo: Json) => pseudo.element === true)) return false;
  if (
    typeof compound.namespace === "string" &&
    modelElementNamespace(element) !== compound.namespace
  )
    return false;
  if (
    compound.tag &&
    String(element.tag ?? "").toLowerCase() !== String(compound.tag).toLowerCase()
  )
    return false;
  const classes = modelClasses(element);
  for (const name of compound.classes ?? []) {
    if (!classes.yes.has(name)) return false;
  }
  const { attrs } = modelAttributes(element);
  for (const id of compound.ids ?? []) {
    if (attrs.get("id") !== id) return false;
  }
  for (const attribute of compound.attributes ?? []) {
    if (!matchAttributeSelector(attribute, element)) return false;
  }
  for (const pseudo of compound.pseudoClasses ?? []) {
    if (!matchPseudoSelector(pseudo, element)) return false;
  }
  return true;
}

function previousElements(element: Json): Json[] {
  const siblings = elementSiblings(element);
  const index = siblings.indexOf(element);
  return index < 0 ? [] : siblings.slice(0, index);
}

function matchComplexSelectorAt(ast: Json, element: Json, compoundIndex: number): boolean {
  const compounds = ast.compounds ?? [];
  if (!matchCompoundSelector(compounds[compoundIndex] ?? {}, element)) return false;
  if (compoundIndex === 0) return true;
  const combinator = ast.combinators?.[compoundIndex - 1] ?? "descendant";
  const previous = compoundIndex - 1;
  if (combinator === "child") {
    return !!element.__parent && matchComplexSelectorAt(ast, element.__parent, previous);
  }
  if (combinator === "descendant") {
    let ancestor = element.__parent;
    while (ancestor) {
      if (matchComplexSelectorAt(ast, ancestor, previous)) return true;
      ancestor = ancestor.__parent;
    }
    return false;
  }
  const preceding = previousElements(element);
  if (combinator === "adjacent-sibling") {
    const sibling = preceding.at(-1);
    return !!sibling && matchComplexSelectorAt(ast, sibling, previous);
  }
  if (combinator === "general-sibling") {
    return preceding.some((sibling) => matchComplexSelectorAt(ast, sibling, previous));
  }
  return false;
}

function matchSelectorAst(ast: Json, element: Json): boolean {
  if (
    !ast ||
    ast.parseError === true ||
    !Array.isArray(ast.compounds) ||
    ast.compounds.length === 0
  )
    return false;
  return matchComplexSelectorAt(ast, element, ast.compounds.length - 1);
}

function descendantsOf(element: Json): Json[] {
  const out: Json[] = [];
  const visit = (node: Json) => {
    for (const child of node.children ?? []) {
      if (
        child.kind === "element" ||
        (typeof child.tag === "string" && Array.isArray(child.style))
      ) {
        out.push(child);
        visit(child);
      }
    }
  };
  visit(element);
  return out;
}

function matchRelativeSelector(ast: Json, element: Json): boolean {
  const compounds = ast.compounds ?? [];
  const combinators = ast.combinators ?? [];
  if (combinators.length === compounds.length && compounds.length > 0) {
    const leading = combinators[0];
    const relativeAst = { ...ast, combinators: combinators.slice(1) };
    const candidates =
      leading === "child"
        ? (element.children ?? []).filter(
            (child: Json) =>
              child.kind === "element" ||
              (typeof child.tag === "string" && Array.isArray(child.style)),
          )
        : leading === "adjacent-sibling"
          ? [elementSiblings(element)[elementIndex(element) + 1]].filter(Boolean)
          : leading === "general-sibling"
            ? elementSiblings(element).slice(elementIndex(element) + 1)
            : descendantsOf(element);
    return candidates.some((candidate: Json) =>
      matchComplexSelectorAt(relativeAst, candidate, compounds.length - 1),
    );
  }
  return descendantsOf(element).some((descendant) => matchSelectorAst(ast, descendant));
}

function nthMatches(argument: string | undefined, index: number): boolean {
  if (!argument) return false;
  const text = argument.trim().toLowerCase().replace(/\s+/g, "");
  if (text === "odd") return index % 2 === 1;
  if (text === "even") return index % 2 === 0;
  if (/^[+-]?\d+$/.test(text)) return index === parseInt(text, 10);
  const match = /^([+-]?\d*)n([+-]\d+)?$/.exec(text);
  if (!match) return false;
  const a =
    match[1] === "" || match[1] === "+" ? 1 : match[1] === "-" ? -1 : parseInt(match[1], 10);
  const b = match[2] ? parseInt(match[2], 10) : 0;
  if (a === 0) return index === b;
  const n = (index - b) / a;
  return Number.isInteger(n) && n >= 0;
}

function matchPseudoSelector(pseudo: Json, element: Json): boolean {
  const name = String(pseudo.name ?? "");
  if (name === "is" || name === "where")
    return (pseudo.selectors ?? []).some((selector: Json) => matchSelectorAst(selector, element));
  if (name === "not")
    return !(pseudo.selectors ?? []).some((selector: Json) => matchSelectorAst(selector, element));
  if (name === "has")
    return (pseudo.selectors ?? []).some((selector: Json) =>
      matchRelativeSelector(selector, element),
    );
  const siblings = elementSiblings(element);
  const index = siblings.indexOf(element) + 1;
  const typeSiblings = siblings.filter(
    (sibling) =>
      String(sibling.tag ?? "").toLowerCase() === String(element.tag ?? "").toLowerCase(),
  );
  const typeIndex = typeSiblings.indexOf(element) + 1;
  switch (name) {
    case "root":
      return !element.__parent;
    case "first-child":
      return index === 1;
    case "last-child":
      return index === siblings.length;
    case "only-child":
      return siblings.length === 1;
    case "nth-child":
      return nthMatches(pseudo.argument, index);
    case "nth-last-child":
      return nthMatches(pseudo.argument, siblings.length - index + 1);
    case "first-of-type":
      return typeIndex === 1;
    case "last-of-type":
      return typeIndex === typeSiblings.length;
    case "only-of-type":
      return typeSiblings.length === 1;
    case "nth-of-type":
      return nthMatches(pseudo.argument, typeIndex);
    case "nth-last-of-type":
      return nthMatches(pseudo.argument, typeSiblings.length - typeIndex + 1);
    case "empty":
      return (element.children ?? []).every((child: Json) => child.kind !== "element");
    case "hover":
    case "active":
    case "focus":
    case "focus-visible":
    case "focus-within":
    case "checked":
    case "disabled":
    case "enabled":
      return false;
    default:
      return false;
  }
}

function ruleWhenApplies(
  rule: Json,
  scheme: string | undefined,
  width: number | undefined,
  rootFontSize: number,
): boolean {
  for (const when of rule.when ?? []) {
    if ((when.unsupported ?? []).length > 0) return false;
    if (when.colorScheme && when.colorScheme !== scheme) return false;
    const bound = (length: Json | undefined) => {
      if (!length) return null;
      if (length.unit === "px") return length.value;
      if (length.unit === "rem" || length.unit === "em") return length.value * rootFontSize;
      return null;
    };
    const min = bound(when.minWidth);
    const max = bound(when.maxWidth);
    if (when.minWidth && min === null) return false;
    if (when.maxWidth && max === null) return false;
    if (min !== null && width !== undefined && width < min) return false;
    if (max !== null && width !== undefined && width > max) return false;
  }
  return true;
}

function normalizeCssProperty(name: string): string {
  return name.replace(/-/g, "").toLowerCase();
}

function ruleSuppliesProperty(rule: Json, cssProperty: string): boolean {
  const wanted = normalizeCssProperty(cssProperty);
  return (rule.declarations ?? []).some(
    (declaration: Json) =>
      normalizeCssProperty(String(declaration.cssProperty ?? "")) === wanted ||
      (declaration.longhands ?? []).some(
        (longhand: Json) => normalizeCssProperty(String(longhand.cssProperty ?? "")) === wanted,
      ) ||
      (declaration.omittedLonghandResets ?? []).some(
        (longhand: Json) => normalizeCssProperty(String(longhand.cssProperty ?? "")) === wanted,
      ),
  );
}

function droppedRulesFor(
  model: Json,
  element: Json,
  cssProperty: string,
  scheme: string | undefined,
  width: number | undefined,
  rootFontSize: number,
): Json[] {
  return (model.builtCssCascade?.rules ?? []).filter(
    (rule: Json) =>
      ruleSuppliesProperty(rule, cssProperty) &&
      ruleWhenApplies(rule, scheme, width, rootFontSize) &&
      matchSelectorAst(rule.selectorAst, element),
  );
}

type ModelVisibility =
  | { state: "hidden"; reason: string }
  | { state: "visible" }
  | { state: "unresolved"; reason: string };

function chromeBoxArea(dom: Json): number {
  const width = Number(dom.rect?.width ?? 0);
  const height = Number(dom.rect?.height ?? 0);
  return Number.isFinite(width) && Number.isFinite(height)
    ? Math.max(0, width) * Math.max(0, height)
    : 0;
}

function chromeHiddenReason(dom: Json, chromeParents: Map<number, Json>): string | null {
  const visibility =
    typeof dom.computed?.visibility === "string"
      ? dom.computed.visibility.trim().toLowerCase()
      : "";
  if (visibility === "hidden" || visibility === "collapse") {
    return `visibility: ${visibility}`;
  }
  const ownDisplay =
    typeof dom.computed?.display === "string" ? dom.computed.display.trim().toLowerCase() : "";
  if (ownDisplay === "none") return "display: none";
  let parent = chromeParents.get(Number(dom.index));
  while (parent) {
    const parentDisplay =
      typeof parent.computed?.display === "string"
        ? parent.computed.display.trim().toLowerCase()
        : "";
    if (parentDisplay === "none") return "ancestor display: none";
    parent = chromeParents.get(Number(parent.index));
  }
  return null;
}

function modelVisibilityState(
  element: Json,
  scheme: string | undefined,
  width: number | undefined,
  rootFontSize: number,
): ModelVisibility {
  let unresolvedDisplay: string | null = null;
  for (let cur: Json | null | undefined = element; cur; cur = cur.__parent) {
    const styles = effectiveStyles(cur, scheme, width, rootFontSize);
    const displayDecl = styles.get("display");
    if (!displayDecl) continue;
    const val = displayDecl.value;
    if (val?.kind === "keyword" && val.value === "none") {
      return {
        state: "hidden",
        reason: cur === element ? "display: none" : "ancestor display: none",
      };
    }
    if (val?.kind === "unresolved" && unresolvedDisplay === null) {
      unresolvedDisplay = String(val.reason ?? "unresolved display");
    }
  }
  let unresolvedVisibility: string | null = null;
  for (let cur: Json | null | undefined = element; cur; cur = cur.__parent) {
    const styles = effectiveStyles(cur, scheme, width, rootFontSize);
    const visDecl = styles.get("visibility");
    if (!visDecl) continue;
    const val = visDecl.value;
    if (val?.kind === "keyword") {
      if (val.value === "hidden" || val.value === "collapse") {
        return {
          state: "hidden",
          reason:
            cur === element ? `visibility: ${val.value}` : `inherited visibility: ${val.value}`,
        };
      }
      if (val.value === "visible") {
        if (unresolvedDisplay !== null) {
          return { state: "unresolved", reason: unresolvedDisplay };
        }
        return { state: "visible" };
      }
      if (val.value === "inherit") continue;
    }
    if (val?.kind === "unresolved") {
      unresolvedVisibility = String(val.reason ?? "unresolved visibility");
      break;
    }
  }
  if (unresolvedDisplay !== null) return { state: "unresolved", reason: unresolvedDisplay };
  if (unresolvedVisibility !== null) return { state: "unresolved", reason: unresolvedVisibility };
  const unmodeledVisibility = (element.unresolvedStyle ?? []).find(
    (entry: Json) =>
      typeof entry.reason === "string" &&
      (entry.reason === "unmodeled property visibility" ||
        entry.reason === "style evidence missing"),
  );
  if (unmodeledVisibility) {
    return { state: "unresolved", reason: String(unmodeledVisibility.reason) };
  }
  return { state: "visible" };
}

function main(): void {
  const options = args(process.argv.slice(2));
  if (!options.model || !options.component || !options.chrome) {
    console.error(
      `usage: node scripts/audit-chrome-oracle.mts --model expanded.json --component COMPONENT --chrome chrome.json [--out report.json] [--alignment identity|order] [--fail-on-wrong] ${provenanceUsage}`,
    );
    process.exit(2);
  }
  const model = readJson(options.model);
  const chrome = readJson(options.chrome);
  const component = (model.components ?? []).find((item: Json) => item.id === options.component);
  if (!component) throw new Error(`component not found: ${options.component}`);
  const scheme = model.documentStyle?.colorScheme;
  const rootFontSize = (() => {
    if (model.documentStyle?.rootFontSize?.unit === "px") {
      return model.documentStyle.rootFontSize.value;
    }
    if (String(component.root?.tag ?? "").toLowerCase() === "html") {
      const rootFont = effectiveStyles(component.root, scheme, chrome.viewport?.width, 16).get(
        "fontSize",
      )?.value;
      const resolved = rootFont ? pxLength(rootFont, 16, 16, true) : null;
      if (resolved !== null) return resolved;
    }
    return 16;
  })();
  const fontSizeCache = new WeakMap<Json, FontSizeState | null>();
  const modelWithParents: Json[] = [];
  const insideOpaquePackageBoundary = (element: Json) => {
    for (let parent = element.__parent; parent; parent = parent.__parent) {
      if (parent.module) return true;
    }
    return false;
  };
  const collected = collectModelElements(component.root);
  const opaqueBoundaryElements = collected.filter(
    (element) => element.module || insideOpaquePackageBoundary(element),
  ).length;
  collected
    .filter((element) => !element.module && !insideOpaquePackageBoundary(element))
    .forEach((element, index) => {
      element.__modelIndex = index;
      modelWithParents.push(element);
    });
  const alignmentMode = options.alignment ?? "identity";
  // The compatibility mode intentionally reproduces the historical audit input:
  // body itself was excluded and pairing started at its first rendered descendant.
  const allChromeBodyElements = bodySubtreeElements(chrome, alignmentMode === "identity");
  const chromeElements = allChromeBodyElements.filter((element: Json) => element.rendered === true);
  const modelAlignment = modelAlignmentElements(modelWithParents);
  const chromeAlignment = chromeAlignmentElements(chromeElements);
  const alignment = alignElements(modelAlignment, chromeAlignment, alignmentMode);
  const chromeParents = chromeParentMap(chrome);
  const rows: Json[] = [];
  const counts = {
    match: 0,
    wrong: 0,
    unresolved: 0,
    styleEvidenceMissing: 0,
    styleEvidenceIncomplete: 0,
    styleEvidenceIncompleteSheets: 0,
    notComparable: 0,
    missing: 0,
    dropped: 0,
    unverifiedLayoutReadUnknown: 0,
    unverifiedNeverSettledTimeDependent: 0,
    unverifiedScriptAnimation: 0,
    unverifiedRandomValues: 0,
    unverifiedLegacyUnseededReference: 0,
  };
  const targetScreens = new Set(
    (model.screens ?? [])
      .filter((screen: Json) => screen.component === options.component)
      .map((screen: Json) => screen.id),
  );
  const incompleteScreens = new Set<string>();
  const incompleteSheets = new Set<string>();
  for (const evidence of model.documentStyle?.styleEvidence ?? []) {
    if (!targetScreens.has(evidence.screen)) continue;
    const sheets = evidence.unreadableStylesheets ?? [];
    if (sheets.length > 0) incompleteScreens.add(evidence.screen);
    for (const sheet of sheets)
      incompleteSheets.add(`${evidence.screen}
${sheet.href}
${sheet.reason}`);
  }
  counts.styleEvidenceIncomplete = incompleteScreens.size;
  counts.styleEvidenceIncompleteSheets = incompleteSheets.size;
  // A model without browserless execution whose target screen records `unproven-script`
  // describes the document before its scripts ran, while the Chrome reference is captured after
  // them. Visibility there can be changed by those scripts (for example a removed `hidden`
  // attribute), so a disagreement is unresolved rather than a proven wrong value.
  const executed = (model.diagnostics ?? []).some(
    (diagnostic: Json) => diagnostic.code === "browserless-execution",
  );
  const preScriptDocument =
    !executed &&
    (model.documentStyle?.styleEvidence ?? []).some(
      (evidence: Json) =>
        targetScreens.has(evidence.screen) && (evidence.observed ?? []).includes("unproven-script"),
    );
  const PRE_SCRIPT_REASON = "pre-script document: unexecuted script effects are unproven";
  const unprovenFontFamilies = unprovenScreenFontFamilies(model);
  const modelToChrome = new Map<Json, number>();
  for (const pair of alignment.pairs) {
    if (pair.tagMatch) {
      modelToChrome.set(
        modelWithParents[pair.modelIndex],
        Number(chromeElements[pair.chromeIndex].index),
      );
    }
  }
  for (const pair of alignment.pairs) {
    const index = pair.modelIndex;
    const element = modelWithParents[pair.modelIndex];
    const dom = chromeElements[pair.chromeIndex];
    if (!pair.tagMatch) continue;
    const styles = effectiveStyles(element, scheme, chrome.viewport?.width, rootFontSize);
    const activeProperties = new Set<string>(styles.keys());
    const chromeHidden = chromeHiddenReason(dom, chromeParents);
    const modelVis = modelVisibilityState(element, scheme, chrome.viewport?.width, rootFontSize);
    if (chromeHidden !== null) {
      const baseRow: Json = {
        elementIndex: index,
        nodeId: element.id,
        tag: element.tag,
        property: "visibility",
        cssProperty: "visibility",
        chrome: chromeHidden,
        alignmentConfidence: pair.confidence,
      };
      if (modelVis.state === "hidden") {
        counts.match += 1;
        rows.push({
          ...baseRow,
          dui: modelVis.reason,
          comparedValue: modelVis.reason,
          outcome: "match",
        });
      } else if (modelVis.state === "unresolved") {
        counts.unresolved += 1;
        if (modelVis.reason === "style evidence missing") counts.styleEvidenceMissing += 1;
        rows.push({
          ...baseRow,
          dui: "unresolved",
          outcome: "unresolved",
          reason: modelVis.reason,
        });
      } else if (preScriptDocument) {
        counts.unresolved += 1;
        rows.push({ ...baseRow, dui: "visible", outcome: "unresolved", reason: PRE_SCRIPT_REASON });
      } else {
        counts.wrong += 1;
        rows.push({
          ...baseRow,
          dui: "visible",
          comparedValue: "visible",
          outcome: "wrong",
          reason: "visibility mismatch: Chrome hides element while dui paints it visible",
        });
      }
    } else if (modelVis.state === "hidden" && modelVis.reason.includes("display: none")) {
      const row: Json = {
        elementIndex: index,
        nodeId: element.id,
        tag: element.tag,
        property: "visibility",
        cssProperty: "display",
        dui: modelVis.reason,
        chrome: dom.computed?.display ?? "rendered",
        alignmentConfidence: pair.confidence,
      };
      // A computed display other than none does not prove a box: a never-rendered element
      // (for example SVG descriptive content) keeps `display: inline` without a layout box.
      // Only a non-empty border box from getBoundingClientRect proves Chrome paints it.
      if (chromeBoxArea(dom) > 0 && preScriptDocument) {
        counts.unresolved += 1;
        rows.push({ ...row, outcome: "unresolved", reason: PRE_SCRIPT_REASON });
      } else if (chromeBoxArea(dom) > 0) {
        counts.wrong += 1;
        rows.push({
          ...row,
          comparedValue: modelVis.reason,
          outcome: "wrong",
          reason:
            "visibility mismatch: dui hides element with display: none while Chrome renders it",
        });
      } else {
        counts.notComparable += 1;
        rows.push({
          ...row,
          outcome: "not-comparable",
          reason: "Chrome element has no box; rendering is not proven",
        });
      }
    }
    const chromeBackgroundImage = dom.computed?.backgroundImage;
    const chromeBackgroundSize = dom.computed?.backgroundSize;
    if (
      typeof chromeBackgroundImage === "string" &&
      chromeBackgroundImage !== "" &&
      chromeBackgroundImage !== "none" &&
      !activeProperties.has("fillLayers") &&
      !(activeProperties.has("dotColor") && activeProperties.has("dotRadius"))
    ) {
      counts.missing += 1;
      const droppedRules = [
        ...droppedRulesFor(
          model,
          element,
          "background-image",
          scheme,
          chrome.viewport?.width,
          rootFontSize,
        ),
        ...droppedRulesFor(
          model,
          element,
          "background-size",
          scheme,
          chrome.viewport?.width,
          rootFontSize,
        ),
      ];
      if (droppedRules.length > 0) counts.dropped += 1;
      rows.push({
        elementIndex: index,
        nodeId: element.id,
        tag: element.tag,
        property: "fillLayers",
        cssProperty: "backgroundImage+backgroundSize",
        chrome: `${chromeBackgroundImage}
${chromeBackgroundSize ?? "auto"}`,
        outcome: droppedRules.length > 0 ? "dropped" : "missing",
        droppedRuleIds: droppedRules.map((rule: Json) => rule.id),
        initial: "none",
        alignmentConfidence: pair.confidence,
      });
    }
    for (const missingProperty of missingAuditProperties) {
      if (declarationCovers(activeProperties, missingProperty)) continue;
      const chromeValue = dom.computed?.[missingProperty.cssProperty];
      if (typeof chromeValue !== "string" || chromeValue === "") continue;
      const parent = chromeParents.get(Number(dom.index));
      const inheritedParentValue = parent?.computed?.[missingProperty.cssProperty];
      if (
        isDefaultComputedValue(
          missingProperty,
          chromeValue,
          inheritedParentValue,
          dom.computed?.color,
        )
      )
        continue;
      counts.missing += 1;
      const droppedRules = droppedRulesFor(
        model,
        element,
        missingProperty.cssProperty,
        scheme,
        chrome.viewport?.width,
        rootFontSize,
      );
      if (droppedRules.length > 0) counts.dropped += 1;
      rows.push({
        elementIndex: index,
        nodeId: element.id,
        tag: element.tag,
        property: missingProperty.modelProperty,
        cssProperty: missingProperty.cssProperty,
        chrome: chromeValue,
        outcome: droppedRules.length > 0 ? "dropped" : "missing",
        droppedRuleIds: droppedRules.map((rule: Json) => rule.id),
        inheritedParentValue,
        initial:
          missingProperty.initial ??
          (missingProperty.currentColorInitial ? "currentColor" : undefined),
        alignmentConfidence: pair.confidence,
      });
    }
    for (const declaration of element.style ?? []) {
      if (styles.get(declaration.property) !== declaration) continue;
      if (redundantUnresolvedShorthand(declaration, activeProperties)) continue;
      const unprovenFamilies =
        declaration.property === "fontFamily"
          ? fontFamilyDependsOnUnproven(declaration.value, unprovenFontFamilies)
          : [];
      if (unprovenFamilies.length > 0) {
        counts.unresolved += 1;
        rows.push({
          elementIndex: index,
          nodeId: element.id,
          tag: element.tag,
          property: declaration.property,
          cssProperty: propertyMap[declaration.property] ?? declaration.property,
          dui: declaration.value,
          chrome: dom.computed?.[propertyMap[declaration.property] ?? declaration.property],
          outcome: "unresolved",
          reason: `font face screen applicability is unknown or absent for ${unprovenFamilies.join(", ")}`,
          alignmentConfidence: pair.confidence,
        });
        continue;
      }
      const audited = comparableValue(
        declaration,
        element,
        styles,
        rootFontSize,
        scheme,
        chrome.viewport?.width,
        fontSizeCache,
      );
      const fillPattern = declaration.property === "fillLayers";
      const cssProperty = fillPattern
        ? "backgroundImage+backgroundSize"
        : (propertyMap[declaration.property] ?? declaration.property);
      const chromeValue = fillPattern
        ? typeof dom.computed?.backgroundImage === "string" &&
          typeof dom.computed?.backgroundSize === "string"
          ? `${dom.computed.backgroundImage}
${dom.computed.backgroundSize}`
          : undefined
        : dom.computed?.[cssProperty];
      const row: Json = {
        elementIndex: index,
        nodeId: element.id,
        tag: element.tag,
        property: declaration.property,
        cssProperty,
        dui: declaration.value,
        chrome: chromeValue,
        alignmentConfidence: pair.confidence,
      };
      if (audited.unresolved) {
        counts.unresolved += 1;
        if (declaration.value.reason === "style evidence missing") counts.styleEvidenceMissing += 1;
        rows.push({ ...row, outcome: "unresolved", reason: declaration.value.reason });
      } else if (!audited.comparable || audited.value === null) {
        counts.notComparable += 1;
        rows.push({
          ...row,
          outcome: "not-comparable",
          reason: audited.note ?? "unsupported model value",
        });
      } else {
        const matched = chromeComparable(audited.value, chromeValue, declaration.property);
        if (matched === true) {
          counts.match += 1;
          rows.push({ ...row, outcome: "match", comparedValue: audited.value });
        } else if (matched === false) {
          counts.wrong += 1;
          rows.push({ ...row, outcome: "wrong", comparedValue: audited.value });
        } else {
          counts.notComparable += 1;
          rows.push({ ...row, outcome: "not-comparable", reason: "unsupported comparison" });
        }
      }
    }
  }
  const pairedModelIndices = new Set(
    alignment.pairs.filter((pair) => pair.tagMatch).map((pair) => pair.modelIndex),
  );
  const unpairedModelElements = modelWithParents.filter((_, idx) => !pairedModelIndices.has(idx));
  const hiddenChromeElements = allChromeBodyElements.filter(
    (element: Json) =>
      element.rendered === false && chromeHiddenReason(element, chromeParents) !== null,
  );
  if (unpairedModelElements.length > 0 && hiddenChromeElements.length > 0) {
    const hiddenAlignment = alignElements(
      modelAlignmentElements(unpairedModelElements),
      chromeAlignmentElements(hiddenChromeElements),
      alignmentMode,
    );
    // Leftover elements pair only under a parent that is already paired with this Chrome
    // element's parent. Without that structural anchor the pair is an unrelated leftover
    // (for example a reference that settled on another screen), not evidence.
    const hiddenPairs = hiddenAlignment.pairs
      .filter((pair) => pair.tagMatch)
      .sort(
        (left, right) =>
          unpairedModelElements[left.modelIndex].__modelIndex -
          unpairedModelElements[right.modelIndex].__modelIndex,
      );
    for (const pair of hiddenPairs) {
      const element = unpairedModelElements[pair.modelIndex];
      const dom = hiddenChromeElements[pair.chromeIndex];
      const chromeParent = chromeParents.get(Number(dom.index));
      if (
        !element.__parent ||
        !chromeParent ||
        modelToChrome.get(element.__parent) !== Number(chromeParent.index)
      ) {
        continue;
      }
      modelToChrome.set(element, Number(dom.index));
      const hiddenReason = chromeHiddenReason(dom, chromeParents);
      if (!hiddenReason) continue;
      const modelVis = modelVisibilityState(element, scheme, chrome.viewport?.width, rootFontSize);
      const baseRow: Json = {
        elementIndex: element.__modelIndex,
        nodeId: element.id,
        tag: element.tag,
        property: "visibility",
        cssProperty: "visibility",
        chrome: hiddenReason,
        alignmentConfidence: pair.confidence,
      };
      if (modelVis.state === "hidden") {
        counts.match += 1;
        rows.push({
          ...baseRow,
          dui: modelVis.reason,
          comparedValue: modelVis.reason,
          outcome: "match",
        });
      } else if (modelVis.state === "unresolved") {
        counts.unresolved += 1;
        if (modelVis.reason === "style evidence missing") counts.styleEvidenceMissing += 1;
        rows.push({
          ...baseRow,
          dui: "unresolved",
          outcome: "unresolved",
          reason: modelVis.reason,
        });
      } else if (preScriptDocument) {
        counts.unresolved += 1;
        rows.push({ ...baseRow, dui: "visible", outcome: "unresolved", reason: PRE_SCRIPT_REASON });
      } else {
        counts.wrong += 1;
        rows.push({
          ...baseRow,
          dui: "visible",
          comparedValue: "visible",
          outcome: "wrong",
          reason: "visibility mismatch: Chrome hides element while dui paints it visible",
        });
      }
    }
  }
  // Form-control state: Chrome paints the live IDL state (value, checkedness, selectedness),
  // which content attributes do not carry. A reference that records it (`control`) is compared
  // with the state an executed model observed (`data-dui-control-*`). A mismatch is wrong; a
  // model that did not observe the state (no settled DOM) is unresolved. References without
  // control evidence add no rows.
  for (const pair of alignment.pairs) {
    if (!pair.tagMatch) continue;
    const dom = chromeElements[pair.chromeIndex];
    const chromeControl = dom.control;
    if (!chromeControl || typeof chromeControl !== "object") continue;
    const element = modelWithParents[pair.modelIndex];
    for (const [field, prop] of CONTROL_STATE_FIELDS) {
      if (!(field in chromeControl)) continue;
      const chromeValue = String(chromeControl[field]);
      const baseRow: Json = {
        elementIndex: pair.modelIndex,
        nodeId: element.id,
        tag: element.tag,
        property: `control.${field}`,
        chrome: chromeValue,
        alignmentConfidence: pair.confidence,
      };
      const observed = literalValue(element.props?.[prop]);
      if (typeof observed !== "string") {
        counts.unresolved += 1;
        rows.push({
          ...baseRow,
          dui: "unresolved",
          outcome: "unresolved",
          reason: "form-control state was not observed: the model has no executed settled DOM",
        });
      } else if (observed === chromeValue) {
        counts.match += 1;
        rows.push({ ...baseRow, dui: observed, comparedValue: observed, outcome: "match" });
      } else {
        counts.wrong += 1;
        rows.push({
          ...baseRow,
          dui: observed,
          comparedValue: observed,
          outcome: "wrong",
          reason: "form-control state mismatch",
        });
      }
    }
  }
  // Screen-level execution evidence (#922 layout reads, #1001 never-settled output) means no row
  // is a fact. Every row is excluded from the comparison counts (not match, wrong, unresolved,
  // missing or not-comparable) and counted once as unverified instead.
  const referenceDeterminism = inspectChromeReferenceDeterminism(chrome);
  const hasElementDeterminismMarkers = componentHasElementDeterminismMarkers(modelWithParents);
  const unverified = unverifiedExecutionScreen(model, component);
  if (unverified) {
    for (const row of rows) {
      if (row.outcome === undefined) continue;
      row.outcomeIfVerified = row.outcome;
      row.outcome = "unverified";
      row.reason = unverified.rowReason;
      delete row.comparedValue;
      counts[unverified.countKey] += 1;
    }
    // Row outcome counts only; styleEvidenceIncomplete(Sheets) is screen evidence and stays.
    for (const key of [
      "match",
      "wrong",
      "unresolved",
      "styleEvidenceMissing",
      "notComparable",
      "missing",
      "dropped",
    ] as const) {
      counts[key] = 0;
    }
  } else if (referenceDeterminism.legacy) {
    for (const row of rows) {
      if (row.outcome === undefined || row.outcome === "unverified") continue;
      const element =
        typeof row.elementIndex === "number" ? modelWithParents[row.elementIndex] : undefined;
      const exclusion = legacyRowDeterminismExclusion(
        model,
        element,
        referenceDeterminism,
        hasElementDeterminismMarkers,
      );
      if (!exclusion) continue;
      if (row.outcome === "match") counts.match -= 1;
      else if (row.outcome === "wrong") counts.wrong -= 1;
      else if (row.outcome === "unresolved") {
        counts.unresolved -= 1;
        if (row.reason === "style evidence missing") counts.styleEvidenceMissing -= 1;
      } else if (row.outcome === "not-comparable") counts.notComparable -= 1;
      else if (row.outcome === "missing") counts.missing -= 1;
      else if (row.outcome === "dropped") counts.dropped -= 1;
      row.outcomeIfVerified = row.outcome;
      row.outcome = "unverified";
      row.reason = exclusion.detail;
      row.exclusion = "legacy-unseeded-reference";
      delete row.comparedValue;
      counts.unverifiedLegacyUnseededReference += 1;
    }
  }
  const report = {
    provenance: comparisonProvenance(model, options.component, chrome, options),
    referenceDeterminism: {
      status: referenceDeterminism.status,
      legacy: referenceDeterminism.legacy,
      unseeded: referenceDeterminism.unseeded,
      ...(referenceDeterminism.determinism ? { recorded: referenceDeterminism.determinism } : {}),
      ...(referenceDeterminism.missing.length ? { missing: referenceDeterminism.missing } : {}),
      excludedRows: counts.unverifiedLegacyUnseededReference,
    },
    model: options.model,
    chrome: options.chrome,
    component: options.component,
    ...(unverified ? { verification: { status: "unverified", reason: unverified.reason } } : {}),
    counts,
    alignment: {
      ...alignment,
      opaqueBoundaryElements,
      tagMismatches: alignment.tagMismatches.map((pair) => ({
        modelIndex: pair.modelIndex,
        chromeIndex: pair.chromeIndex,
        model: modelWithParents[pair.modelIndex]?.tag,
        chrome: chromeElements[pair.chromeIndex]?.tag,
        confidence: pair.confidence,
      })),
      lowConfidence: alignment.lowConfidence.map((pair) => ({
        modelIndex: pair.modelIndex,
        chromeIndex: pair.chromeIndex,
        model: modelWithParents[pair.modelIndex]?.tag,
        chrome: chromeElements[pair.chromeIndex]?.tag,
        confidence: pair.confidence,
        score: pair.score,
      })),
    },
    wrong: rows.filter((row) => row.outcome === "wrong"),
    missingRows: rows.filter((row) => row.outcome === "missing"),
    droppedRows: rows.filter((row) => row.outcome === "dropped"),
    rows,
  };
  console.log(provenanceSummary(report.provenance));
  const output = JSON.stringify(report, null, 2);
  if (options.out) writeFileSync(options.out, `${output}\n`);
  console.log(
    `match ${counts.match}; wrong ${counts.wrong}; unresolved ${counts.unresolved}; unverified (layout read unknown) ${counts.unverifiedLayoutReadUnknown}; unverified (never-settled time-dependent) ${counts.unverifiedNeverSettledTimeDependent}; unverified (script animation) ${counts.unverifiedScriptAnimation}; unverified (random values) ${counts.unverifiedRandomValues}; unverified (legacy unseeded reference) ${counts.unverifiedLegacyUnseededReference}; styleEvidenceMissing ${counts.styleEvidenceMissing}; styleEvidenceIncomplete ${counts.styleEvidenceIncomplete}; not-comparable ${counts.notComparable}; missing ${counts.missing}; dropped ${counts.dropped}; paired ${alignment.paired}/${modelWithParents.length}; unpaired model ${alignment.unpairedModel}, chrome ${alignment.unpairedChrome}; tag mismatches ${alignment.tagMismatches.length}; low confidence ${alignment.lowConfidence.length}; mean confidence ${alignment.meanConfidence.toFixed(2)}`,
  );
  for (const row of report.wrong.slice(0, 80)) {
    console.log(
      `wrong ${row.tag}[${row.elementIndex}] ${row.property}: dui=${JSON.stringify(row.comparedValue ?? row.dui)} chrome=${JSON.stringify(row.chrome)}`,
    );
  }
  for (const row of report.droppedRows.slice(0, 40)) {
    console.log(
      `dropped ${row.tag}[${row.elementIndex}] ${row.property}: chrome=${JSON.stringify(row.chrome)} rules=${JSON.stringify(row.droppedRuleIds)}`,
    );
  }
  for (const row of report.missingRows.slice(0, 40)) {
    console.log(
      `missing ${row.tag}[${row.elementIndex}] ${row.property}: chrome=${JSON.stringify(row.chrome)}`,
    );
  }
  if (alignment.tagMismatches.length > 0)
    console.log(`tag mismatches: ${alignment.tagMismatches.length}`);
  if (options.failOnWrong && counts.wrong > 0) process.exit(1);
}

main();
