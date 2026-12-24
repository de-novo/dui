import {
  Json,
  keywordCss,
  RenderInput,
  RenderScope,
  StyleValues,
  UnresolvedIssue,
} from "./values.js";
import { conditionActive, evaluateExpr } from "./expressions.js";
import { fillPositionCss } from "./fills.js";
import { positiveLengthValue } from "./props.js";

export const REPLACED_ELEMENT_TAGS = new Set([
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
export const REPLACED_SIZE_PROPERTIES = new Set([
  "width",
  "height",
  "minWidth",
  "maxWidth",
  "minHeight",
  "maxHeight",
]);

export function missingReplacedDimension(
  values: StyleValues,
  property: "width" | "height",
): boolean {
  const value = values[property];
  return value === undefined || (value.kind === "keyword" && value.value === "auto");
}

// A winning but unproven sizing declaration is not the same as no sizing declaration.
// In a real browser an omitted SVG size falls back to the default object size or to
// ratio/container negotiation. Keep the whole replaced size at the renderer's unknown
// zero representation instead of letting the browser invent that fallback.
export function unprovenReplacedSizeReason(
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

export type HtmlNonNegativeInteger =
  | { kind: "value"; value: number }
  | { kind: "invalid" }
  | { kind: "unproven" };

// HTML reflects canvas dimensions as `unsigned long`; reflection uses the inclusive
// range 0..=2^31-1. Larger attribute integers are syntactically valid, but finite
// canvas implementations do not prove that they use the mathematical value as the
// bitmap dimension. They must not fall back to the default because they are not
// parse errors; the dependent fit stays unproven instead.
export const MAX_PROVEN_CANVAS_DIMENSION = 2147483647;

export function htmlNonNegativeInteger(value: unknown): HtmlNonNegativeInteger {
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

export function canvasBitmapDimension(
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

export function provenReplacedNaturalDimensions(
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
export function applyReplacedContentFit(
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

export function neutralizeUnprovenReplacedSize(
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
