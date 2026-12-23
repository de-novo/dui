import { Json, RenderInput, scalarCss, UnresolvedIssue } from "./values.js";
import { fillPaintCss } from "./fills.js";

export const MARKER_FONT_PROPERTIES = [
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

export function listMarkerIssue(unresolved: UnresolvedIssue[], text: string, reason: string): void {
  if (!unresolved.some((issue) => issue.property === "listMarker" && issue.reason === reason))
    unresolved.push({ property: "listMarker", text, reason });
}

export function listMarkerFontVariables(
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

export function applyListMarker(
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
