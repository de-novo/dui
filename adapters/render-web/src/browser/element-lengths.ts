import { Json, lengthCss, RenderInput, scalarCss } from "./values.js";

/**
 * A length in pixels as dui resolves it for the element's own text: the browser resolves it
 * on the element, so font units come from the element's own font and line height, root units
 * from the root, and a clamp from its least, preferred and largest lengths. A percentage is of
 * the element's font size.
 */
export function ownLengthPx(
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
export function elementLengthPx(element: HTMLElement, css: string): number | undefined {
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

export function elementFontSize(element: HTMLElement): number {
  return Number.parseFloat(window.getComputedStyle(element).fontSize) || 16;
}
