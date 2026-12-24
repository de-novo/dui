type Json = Record<string, any>;
type Issue = { property?: string; text: string; reason: string };

/**
 * Native text properties that CSS has no property for, written as the plain CSS construction
 * that draws the same thing by the platform's documented definition. Nothing here reads a dui
 * layout result: the constructions are laid out by the browser itself.
 *
 * - `firstBaselineOffset` (Android `firstBaselineToTopHeight`): the top padding becomes what
 *   puts the first baseline that far below the top, never less than zero. An empty inline-block
 *   strut of that height before the text has its baseline at its bottom edge, so the first
 *   baseline sits at the larger of the offset and its own place.
 * - `lastBaselineOffset` (Android `lastBaselineToBottomHeight`): the same at the bottom, with a
 *   strut that reaches that far below the last baseline.
 * - `minLines` (Android `minLines`): the content box is at least that many line heights tall,
 *   CSS `min-height` in `lh`.
 * - `minLineBoxHeight`, `maxLineBoxHeight` (`NSParagraphStyle` minimum and maximum line
 *   height): the line height is kept between them, the minimum winning, as CSS `clamp()`.
 * - `lineHeightMultiple` (`NSParagraphStyle.lineHeightMultiple`) is reported: CSS has no line
 *   height that is a multiple of the font's own normal line height.
 * - `leadingDistribution` (Flutter `TextLeadingDistribution`): the share of the leading above
 *   the glyphs. CSS splits it evenly, so the text moves down by the share past one half of
 *   the leading, `line-height` less the font's ascent and descent as the browser measures and
 *   rounds them.
 * - `paragraphSpacing` (`NSParagraphStyle.paragraphSpacing`): extra room after a line that
 *   ends a paragraph. A strut aligned to the line top, one line height plus the spacing tall,
 *   ends each such line.
 * - `glyphScaleX` (Android `textScaleX`): glyphs and their advances stretch along the line,
 *   a horizontal scale about the start of the text. It is drawn for one unbroken line only.
 * - `glyphSkewX` (`NSAttributedString` obliqueness): glyphs lean by that much per unit of
 *   height about their baseline, a CSS skew about the end of an inline box trimmed to its
 *   alphabetic baseline. Advances do not change.
 * - `lineThroughColor`, `lineThroughStyle`: the strikethrough of the text in its own color and
 *   style, a line-through decoration of an inner span, which CSS draws under the decorations
 *   of the element itself.
 * - `textWidthBasis: longest-line` (Flutter `TextWidthBasis.longestLine`): the box is as wide
 *   as its longest line. Where every line ends at a forced break that is `max-content`.
 *
 * The function is serialized into the page, so it takes everything it needs as arguments.
 */
export function nativeText(
  element: HTMLElement,
  values: Record<string, Json | undefined>,
  scalar: (value: Json) => string | undefined,
  unresolved: Issue[],
): void {
  const style = element.style;
  const report = (property: string, reason: string) =>
    unresolved.push({
      property,
      text: `${property}: ${JSON.stringify(values[property]?.value)}`,
      reason,
    });
  // A length, or a CSS clamp() or calc() of lengths, which the browser resolves alike.
  const length = (property: string) => {
    const value = values[property];
    return value && ["length", "clamp", "lengthExpression"].includes(value.kind)
      ? scalar(value)
      : undefined;
  };
  const number = (property: string) => {
    const value = values[property];
    return value?.kind === "number" ? Number(value.value) : undefined;
  };
  const textOnly = [...element.childNodes].every(
    (node) =>
      node.nodeType === Node.TEXT_NODE ||
      (node as HTMLElement).dataset?.duiNativeText !== undefined,
  );
  // Glyph rules are drawn on the elements that hold the text. An element with only elements
  // inside passes them on; one that mixes its own text with elements cannot carry them.
  const ownText = [...element.childNodes].some(
    (node) => node.nodeType === Node.TEXT_NODE && (node.textContent ?? "").trim() !== "",
  );
  const ownPseudo =
    element.dataset.duiBefore !== undefined || element.dataset.duiAfter !== undefined;

  for (const [property, side, css] of [
    ["firstBaselineOffset", "duiFirstBaseline", "--dui-first-baseline"],
    ["lastBaselineOffset", "duiLastBaseline", "--dui-last-baseline"],
  ] as const) {
    delete element.dataset[side];
    const offset = length(property);
    if (offset === undefined) continue;
    // The baselines are those of the element's own text (Android `TextView`); the rule does
    // not apply to a box of other boxes, which has no baseline of its own to move.
    if (!ownText) continue;
    if (ownPseudo || element.dataset.duiLineSpacing !== undefined) {
      report(property, "the element's own generated content takes the place of the strut");
      continue;
    }
    element.dataset[side] = "";
    style.setProperty(css, offset);
    style.setProperty(property === "firstBaselineOffset" ? "padding-top" : "padding-bottom", "0px");
  }

  const lines = number("minLines");
  if (lines !== undefined && lines > 0) style.minHeight = `${lines}lh`;

  const multiple = number("lineHeightMultiple");
  const ownHeight = values.lineHeight;
  if (multiple !== undefined && (ownHeight === undefined || ownHeight.value === "normal"))
    report("lineHeightMultiple", "CSS has no line height relative to the font's normal one");

  const least = length("minLineBoxHeight");
  const most = length("maxLineBoxHeight");
  if (least !== undefined || most !== undefined) {
    const own = values.lineHeight;
    const height =
      own?.kind === "length"
        ? scalar(own)
        : own?.kind === "number"
          ? `calc(${Number(own.value)} * 1em)`
          : undefined;
    if (height === undefined) {
      // Inherited bounds pass through boxes without lines of their own.
      if (ownText)
        for (const property of ["minLineBoxHeight", "maxLineBoxHeight"])
          if (values[property]) report(property, "a normal line height has no CSS length to bound");
    } else {
      const bounded = most === undefined ? height : `min(${height}, ${most})`;
      style.lineHeight = least === undefined ? bounded : `max(${least}, ${bounded})`;
    }
  }

  const basis = values.textWidthBasis;
  if (basis?.kind === "keyword" && basis.value === "longest-line" && textOnly && ownText) {
    const soft = !["pre", "pre-wrap", "pre-line", "break-spaces"].includes(
      String(values.whiteSpace?.value ?? "normal"),
    );
    if (soft || style.width)
      report("textWidthBasis", "only lines that end at forced breaks have a CSS width");
    else style.width = "max-content";
  }

  // The inner span carries what applies to the glyphs and not to the box.
  const share = values.leadingDistribution;
  const scale = number("glyphScaleX");
  const skew = number("glyphSkewX");
  const through = values.lineThroughColor ?? values.lineThroughStyle;
  const paragraph = length("paragraphSpacing");
  const wanted =
    (share !== undefined && !(share.kind === "number" && share.value === 0.5)) ||
    (scale !== undefined && scale !== 1) ||
    (skew !== undefined && skew !== 0) ||
    through !== undefined ||
    (paragraph !== undefined && paragraph !== "0px");
  const existing = element.querySelector(":scope > [data-dui-native-text]") as HTMLElement | null;
  if (!wanted) {
    if (existing)
      existing.replaceWith(document.createTextNode(existing.dataset.duiNativeText ?? ""));
    return;
  }
  if (!textOnly) {
    if (ownText)
      for (const property of [
        "leadingDistribution",
        "glyphScaleX",
        "glyphSkewX",
        "lineThroughColor",
        "lineThroughStyle",
        "paragraphSpacing",
      ])
        if (values[property]) report(property, "drawn on an element whose content is text only");
    return;
  }
  // The first styling pass runs before the text is in place; a later pass wraps it.
  if (!element.firstChild) return;
  const text = [...element.childNodes]
    .map((node) =>
      node === existing ? (existing.dataset.duiNativeText ?? "") : (node.textContent ?? ""),
    )
    .join("");
  const inner = existing ?? document.createElement("span");
  inner.dataset.duiNativeText = text;
  inner.replaceChildren();
  const preserved = ["pre", "pre-wrap", "pre-line", "break-spaces"].includes(
    String(values.whiteSpace?.value ?? "normal"),
  );
  const parts = paragraph !== undefined && preserved ? text.split("\n") : [text];
  parts.forEach((part, index) => {
    inner.append(document.createTextNode(part));
    if (index === parts.length - 1) return;
    const strut = document.createElement("span");
    strut.style.cssText = `display:inline-block;width:0;vertical-align:top;height:calc(1lh + ${paragraph})`;
    inner.append(strut, document.createTextNode("\n"));
  });
  element.replaceChildren(inner);
  const css = inner.style;
  css.cssText = "";
  const transforms: string[] = [];
  const metrics = () => {
    const computed = getComputedStyle(element);
    const context = document.createElement("canvas").getContext("2d");
    if (!context) return undefined;
    context.font = computed.font;
    const measured = context.measureText("x");
    const lineHeight = Number.parseFloat(computed.lineHeight);
    if (!Number.isFinite(lineHeight)) return undefined;
    const ascent = Math.round(measured.fontBoundingBoxAscent);
    const descent = Math.round(measured.fontBoundingBoxDescent);
    return { ascent, descent, leading: lineHeight - ascent - descent };
  };
  if (share !== undefined) {
    const font = metrics();
    const above =
      share.kind === "keyword" && share.value === "proportional"
        ? font && font.ascent / (font.ascent + font.descent)
        : share.kind === "number"
          ? Number(share.value)
          : undefined;
    if (!font || above === undefined)
      report("leadingDistribution", "a normal line height has no measured leading");
    else {
      css.position = "relative";
      css.top = `${(above - 0.5) * font.leading}px`;
    }
  }
  if (scale !== undefined && scale !== 1) {
    css.display = "inline-block";
    css.whiteSpace = "nowrap";
    transforms.push(`scaleX(${scale})`);
  }
  if (skew !== undefined && skew !== 0) {
    // The lean is about the baseline: the inline box trimmed to its alphabetic baseline ends
    // there (CSS Inline 3 text-box), wherever the layout puts it.
    css.display = "inline-block";
    css.setProperty("text-box", "trim-end text alphabetic");
    css.transformOrigin = "0 100%";
    transforms.push(`skewX(${-Math.atan(skew)}rad)`);
  }
  if (transforms.length) {
    css.transform = transforms.join(" ");
    css.transformOrigin ||= "0 0";
  }
  if (through !== undefined) {
    const lines = String(values.textDecorationLine?.value ?? "none").split(" ");
    if (!lines.includes("line-through")) return;
    style.textDecorationLine = lines.filter((line) => line !== "line-through").join(" ") || "none";
    const color = values.lineThroughColor;
    const lineStyle = values.lineThroughStyle?.value;
    css.textDecorationLine = "line-through";
    css.textDecorationColor =
      color && !(color.kind === "keyword" && color.value === "auto")
        ? (scalar(color) ?? "currentcolor")
        : style.textDecorationColor || "currentcolor";
    css.textDecorationStyle =
      lineStyle && lineStyle !== "auto" ? String(lineStyle) : style.textDecorationStyle || "solid";
    if (style.textDecorationThickness) css.textDecorationThickness = style.textDecorationThickness;
  }
}
