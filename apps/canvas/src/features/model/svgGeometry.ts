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

const unsafeAttribute = /^(?:href|xlink:href|src|srcset|poster|action|formaction|on[a-z0-9-]*)$/i;
const resourceValue = /url\s*\(|javascript:|https?:|\/\/|data:/i;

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
 * Missing, non-literal, and resource values stay unknown.
 * Names this path does not draw are ignored, the same as other non-visual props.
 */
export function svgAttributeDecision(name: string, raw: unknown): SvgAttributeDecision {
  const key = name.toLowerCase();
  if (unsafeAttribute.test(key)) return { kind: "unknown" };
  if (!literalAttributes.has(key)) return { kind: "ignore" };
  if (typeof raw === "number") {
    if (!Number.isFinite(raw)) return { kind: "unknown" };
    return { kind: "apply", name: attributeCase[key] ?? key, value: String(raw) };
  }
  if (typeof raw !== "string") return { kind: "unknown" };
  if (resourceValue.test(raw)) return { kind: "unknown" };
  return { kind: "apply", name: attributeCase[key] ?? key, value: raw };
}
