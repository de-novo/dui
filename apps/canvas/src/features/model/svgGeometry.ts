/** Literal SVG geometry and paint for source-backed cards. */

export const SVG_NAMESPACE = "http://www.w3.org/2000/svg";

const geometryTags = new Set([
  "svg",
  "g",
  "circle",
  "ellipse",
  "line",
  "path",
  "polygon",
  "polyline",
  "rect",
]);

/** SVG tags that load a resource, run code, or embed another document. */
const omittedResourceTags = new Set(["foreignobject", "use", "image"]);

/** JSX camelCase names that are not recovered by lowercasing. */
const jsxNames: Record<string, string> = {
  viewBox: "viewBox",
  preserveAspectRatio: "preserveAspectRatio",
  pathLength: "pathLength",
  strokeWidth: "stroke-width",
  strokeLinecap: "stroke-linecap",
  strokeLinejoin: "stroke-linejoin",
  strokeMiterlimit: "stroke-miterlimit",
  strokeDasharray: "stroke-dasharray",
  strokeDashoffset: "stroke-dashoffset",
  strokeOpacity: "stroke-opacity",
  fillOpacity: "fill-opacity",
  fillRule: "fill-rule",
};

const attributeCase: Record<string, string> = {
  viewbox: "viewBox",
  preserveaspectratio: "preserveAspectRatio",
  pathlength: "pathLength",
};

const literalAttributes = new Set([
  "viewbox",
  "preserveaspectratio",
  "pathlength",
  "x",
  "y",
  "x1",
  "y1",
  "x2",
  "y2",
  "cx",
  "cy",
  "r",
  "rx",
  "ry",
  "width",
  "height",
  "d",
  "points",
  "transform",
  "fill",
  "stroke",
  "stroke-width",
  "stroke-linecap",
  "stroke-linejoin",
  "stroke-miterlimit",
  "stroke-dasharray",
  "stroke-dashoffset",
  "stroke-opacity",
  "fill-opacity",
  "fill-rule",
  "opacity",
  "color",
]);

const paintAttributes = new Set(["fill", "stroke", "color"]);

/**
 * Plain color names the HTML CSS parser proves, plus the SVG paint keywords
 * `none` and `currentColor`. Functions, escapes, and other names stay unknown.
 */
const plainColorNames = new Set([
  "none",
  "transparent",
  "currentcolor",
  "black",
  "white",
  "red",
  "blue",
  "green",
]);

const keywordAttributes: Record<string, ReadonlySet<string>> = {
  "stroke-linecap": new Set(["butt", "round", "square"]),
  "stroke-linejoin": new Set(["miter", "round", "bevel"]),
  "fill-rule": new Set(["nonzero", "evenodd"]),
};

const lengthAttributes = new Set([
  "x",
  "y",
  "x1",
  "y1",
  "x2",
  "y2",
  "cx",
  "cy",
  "r",
  "rx",
  "ry",
  "width",
  "height",
  "stroke-width",
  "stroke-miterlimit",
  "stroke-dashoffset",
]);

const unitlessAttributes = new Set(["pathLength", "opacity", "stroke-opacity", "fill-opacity"]);

const unsafeAttribute = /^(?:href|xlink:href|src|srcset|poster|action|formaction|on[a-z0-9-]*)$/i;

const NUMBER = String.raw`[+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?`;
const LENGTH = `${NUMBER}(?:px|pt|pc|mm|cm|in|em|ex|%)?`;
const VIEW_BOX = `${NUMBER}(?:\\s+${NUMBER}){3}`;
const PRESERVE_ASPECT_RATIO = `none|x(?:Min|Mid|Max)Y(?:Min|Mid|Max)(?:\\s+(?:meet|slice))?`;
const PATH_DATA = String.raw`[MmLlHhVvCcSsQqTtAaZz][MmLlHhVvCcSsQqTtAaZz0-9eE+\-.,\s]*`;
const TRANSFORM_FN = `(?:translate|scale|rotate|skewX|skewY|matrix)\\(\\s*${NUMBER}(?:[\\s,]+${NUMBER})*\\s*\\)`;
const TRANSFORM = `${TRANSFORM_FN}(?:\\s+${TRANSFORM_FN})*`;
const LENGTH_LIST = `${LENGTH}(?:[\\s,]+${LENGTH})*`;

function matches(pattern: string, value: string): boolean {
  return new RegExp(`^(?:${pattern})$`).test(value);
}

function canonicalName(name: string): string | undefined {
  if (unsafeAttribute.test(name)) return undefined;
  const key = name.toLowerCase();
  if (unsafeAttribute.test(key)) return undefined;
  return jsxNames[name] ?? attributeCase[key] ?? (literalAttributes.has(key) ? key : undefined);
}

function plainPaint(value: string): string | undefined {
  if (/^[A-Za-z]+$/.test(value) && plainColorNames.has(value.toLowerCase())) return value;
  if (/^#(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$/.test(value))
    return value;
  return undefined;
}

function plainPoints(value: string): string | undefined {
  if (!matches(`${NUMBER}(?:[\\s,]+${NUMBER})*`, value)) return undefined;
  const count = value.split(/[\s,]+/).filter(Boolean).length;
  return count >= 2 && count % 2 === 0 ? value : undefined;
}

function plainAttributeValue(canonical: string, raw: unknown): string | undefined {
  if (typeof raw === "number") {
    if (!Number.isFinite(raw)) return undefined;
    if (lengthAttributes.has(canonical) || unitlessAttributes.has(canonical)) return String(raw);
    return undefined;
  }
  if (typeof raw !== "string" || raw.length === 0) return undefined;
  if (paintAttributes.has(canonical)) return plainPaint(raw);
  const keywords = keywordAttributes[canonical];
  if (keywords) return keywords.has(raw) ? raw : undefined;
  if (lengthAttributes.has(canonical)) return matches(LENGTH, raw) ? raw : undefined;
  if (unitlessAttributes.has(canonical)) return matches(NUMBER, raw) ? raw : undefined;
  if (canonical === "stroke-dasharray") return matches(LENGTH_LIST, raw) ? raw : undefined;
  if (canonical === "viewBox") return matches(VIEW_BOX, raw) ? raw : undefined;
  if (canonical === "preserveAspectRatio")
    return matches(PRESERVE_ASPECT_RATIO, raw) ? raw : undefined;
  if (canonical === "d") return matches(PATH_DATA, raw) ? raw : undefined;
  if (canonical === "points") return plainPoints(raw);
  if (canonical === "transform") return matches(TRANSFORM, raw) ? raw : undefined;
  return undefined;
}

export function isSvgGeometryTag(tag: string): boolean {
  return geometryTags.has(tag.toLowerCase());
}

export function isOmittedSvgResourceTag(tag: string): boolean {
  return omittedResourceTags.has(tag.toLowerCase());
}

export type SvgAttributeDecision =
  | { kind: "ignore" }
  | { kind: "unknown" }
  | { kind: "apply"; name: string; value: string };

/**
 * One source attribute on an SVG geometry element.
 * Supported literals are written with SVG attribute case.
 * Paint accepts only plain source-proven colors. Missing values, functions,
 * and CSS escapes stay unknown. Names this path does not draw are ignored.
 */
export function svgAttributeDecision(name: string, raw: unknown): SvgAttributeDecision {
  if (unsafeAttribute.test(name) || unsafeAttribute.test(name.toLowerCase()))
    return { kind: "unknown" };
  const canonical = canonicalName(name);
  if (!canonical) return { kind: "ignore" };
  const value = plainAttributeValue(canonical, raw);
  if (value === undefined) return { kind: "unknown" };
  return { kind: "apply", name: canonical, value };
}

export type SvgPropWrite = { name: string; raw: unknown; known: boolean };

export type FoldedSvgAttributes = {
  apply: { name: string; value: string }[];
  reuse: { name: string; raw: unknown }[];
  unknown: string[];
};

/**
 * Later writes override earlier ones. An unknown paint or geometry value
 * removes an earlier value of that attribute. Ignored names stay available
 * for mounted attributes such as role and aria-label.
 */
export function foldSvgAttributes(writes: readonly SvgPropWrite[]): FoldedSvgAttributes {
  const apply = new Map<string, { name: string; value: string }>();
  const reuse = new Map<string, { name: string; raw: unknown }>();
  const unknown = new Map<string, string>();
  for (const write of writes) {
    const key = write.name.toLowerCase();
    if (unsafeAttribute.test(key)) {
      unknown.set(key, write.name);
      continue;
    }
    const canonical = canonicalName(write.name);
    if (!canonical) {
      if (!write.known) continue;
      reuse.set(write.name, { name: write.name, raw: write.raw });
      continue;
    }
    if (!write.known) {
      apply.delete(canonical);
      unknown.set(canonical, write.name);
      continue;
    }
    const decision = svgAttributeDecision(write.name, write.raw);
    if (decision.kind === "apply") {
      unknown.delete(canonical);
      apply.set(canonical, { name: decision.name, value: decision.value });
      continue;
    }
    if (decision.kind === "unknown") {
      apply.delete(canonical);
      unknown.set(canonical, write.name);
    }
  }
  return {
    apply: [...apply.values()],
    reuse: [...reuse.values()],
    unknown: [...unknown.values()],
  };
}
