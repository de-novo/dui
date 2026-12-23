type Json = Record<string, any>;
type Issue = { property?: string; text: string; reason: string };

/**
 * The line strut (Flutter `StrutStyle`) as plain CSS. CSS starts every line box with a strut
 * of the block's own font and line height (CSS 2.1 §10.8.1), so the block takes the strut's
 * font and line height and an inner span gives the text back its own. `lineStrutMode: exact`
 * gives the span a line height of 0, so only the strut sizes the lines, as long as the strut
 * reaches the point halfway up the text's glyphs that such a span still puts on the line.
 *
 * CSS can draw a strut line height of `normal` with the font's own leading, and a number with
 * a leading in font sizes shared out evenly: `line-height` of their sum. Other combinations
 * are reported. The strut is drawn on elements whose content is text only.
 *
 * The function is serialized into the page, so it takes everything it needs as arguments.
 */
export function lineStrut(
  element: HTMLElement,
  values: Record<string, Json | undefined>,
  ownLength: (value: Json) => number | undefined,
  unresolved: Issue[],
): void {
  const report = (property: string, reason: string) =>
    unresolved.push({
      property,
      text: `${property}: ${JSON.stringify(values[property]?.value)}`,
      reason,
    });
  const auto = (property: string) => {
    const value = values[property];
    return value === undefined || (value.kind === "keyword" && value.value === "auto");
  };
  const custom = [
    "lineStrutFontFamily",
    "lineStrutFontSize",
    "lineStrutFontWeight",
    "lineStrutFontStyle",
    "lineStrutLineHeight",
  ].some((property) => !auto(property));
  const exact = values.lineStrutMode?.kind === "keyword" && values.lineStrutMode.value === "exact";
  const existing = element.querySelector(":scope > [data-dui-line-strut]") as HTMLElement | null;
  if (!custom && !exact) {
    if (existing) existing.replaceWith(...existing.childNodes);
    return;
  }
  // An element whose content is all block boxes has no line boxes of its own for a strut
  // to start, like the parent of an inherit cell; it keeps its own style.
  const lineless = [...element.childNodes].every(
    (node) =>
      node.nodeType === Node.COMMENT_NODE ||
      (node.nodeType === Node.ELEMENT_NODE &&
        node !== existing &&
        !/^(inline|ruby|contents)/.test(getComputedStyle(node as Element).display)),
  );
  if (lineless && element.firstChild) return;
  const height = strutLineHeight(values, auto);
  if (typeof height === "object") {
    report(height.property, height.reason);
    return;
  }
  const textOnly = [...element.childNodes].every(
    (node) =>
      node.nodeType === Node.TEXT_NODE ||
      (node as HTMLElement).dataset?.duiNativeText !== undefined ||
      node === existing,
  );
  if (!textOnly) {
    report("lineStrutMode", "drawn on an element whose content is text only");
    return;
  }
  // The first styling pass runs before the text is in place; a later pass wraps it.
  if (!element.firstChild) return;
  const own = getComputedStyle(element);
  const inner =
    (element.querySelector(":scope > [data-dui-native-text]") as HTMLElement | null) ??
    existing ??
    document.createElement("span");
  if (!inner.isConnected) {
    inner.dataset.duiLineStrut = "";
    inner.append(...element.childNodes);
    element.append(inner);
  }
  const css = inner.style;
  css.fontFamily = own.fontFamily;
  css.fontSize = own.fontSize;
  css.fontWeight = own.fontWeight;
  css.fontStyle = own.fontStyle;
  css.lineHeight = exact ? "0" : own.lineHeight;
  const style = element.style;
  // A strut font size counts font units from the element's own font, not its parent's.
  const size = values.lineStrutFontSize;
  if (!auto("lineStrutFontSize") && size) {
    const px = ownLength(size);
    if (px === undefined) report("lineStrutFontSize", "the length is not resolved on the element");
    else style.fontSize = `${px}px`;
  }
  const family = values.lineStrutFontFamily;
  if (!auto("lineStrutFontFamily") && family) style.fontFamily = String(family.value);
  const weight = values.lineStrutFontWeight;
  if (weight?.kind === "number") style.fontWeight = String(weight.value);
  const italic = values.lineStrutFontStyle;
  if (!auto("lineStrutFontStyle") && italic) style.fontStyle = String(italic.value);
  if (height !== undefined) style.lineHeight = height;
}

/** The strut's CSS line height, nothing to keep the block's own, or why CSS has none. */
export function strutLineHeight(
  values: Record<string, Json | undefined>,
  auto: (property: string) => boolean,
): string | undefined | { property: string; reason: string } {
  if (auto("lineStrutLineHeight")) return undefined;
  const height = values.lineStrutLineHeight;
  const leading = values.lineStrutLeading;
  const fontLeading = leading === undefined || leading.kind === "keyword";
  if (height?.kind === "keyword") {
    if (fontLeading) return "normal";
    return {
      property: "lineStrutLeading",
      reason: "CSS has no normal line height with a leading other than the font's",
    };
  }
  if (fontLeading)
    return {
      property: "lineStrutLeading",
      reason: "CSS cannot add the font's own leading to a line height in font sizes",
    };
  const share = auto("lineStrutLeadingDistribution")
    ? (values.leadingDistribution ?? { kind: "number", value: 0.5 })
    : values.lineStrutLeadingDistribution;
  if (!(share?.kind === "number" && share.value === 0.5))
    return {
      property: "lineStrutLeadingDistribution",
      reason: "CSS shares the extra room of a line height out evenly",
    };
  return String(Number(height?.value) + Number(leading.value));
}
