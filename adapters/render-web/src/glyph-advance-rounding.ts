/**
 * `glyphAdvanceRounding: device-pixel`, which CSS has no word for: the advance of each glyph
 * is rounded to a pixel of the screen, before kerning and letter spacing, and lines break by
 * the rounded advances (Android text with font hinting, Compose `TextMotion.Static`). `whole`
 * rounds it to a whole px (Pango with hinted metrics).
 *
 * The renderer writes the inherited keyword as `--dui-glyph-advance-rounding`. This pass
 * measures the advance of each character of an element's own text in its font, and puts the
 * character in a span whose letter spacing adds what rounding adds. A span ends the shaping
 * of the text around it, so a text in which two neighbours are kerned or joined (their pair
 * is not as wide as the two apart) keeps its text, as does one in a block of
 * `textWidthRounding`, which measured it before; both are reported with
 * `glyphAdvanceRounding` in `data-dui-unresolved`.
 *
 * `clearGlyphRounding` takes the spans away before the passes that read the text run again;
 * `roundGlyphAdvances` runs after them, on the element's own text or on the text of the block
 * that `letterSpacingEdges` gave it.
 *
 * The functions are serialized into the page, so they take everything they need as arguments.
 */
export function clearGlyphRounding(root: HTMLElement): void {
  for (const glyph of root.querySelectorAll("[data-dui-glyph]")) {
    const parent = glyph.parentNode;
    glyph.replaceWith(...glyph.childNodes);
    parent?.normalize();
  }
}

export function roundGlyphAdvances(root: HTMLElement): void {
  const report = (element: HTMLElement) => {
    const parts = (element.dataset.duiUnresolved ?? "").split(" ").filter(Boolean);
    if (!parts.includes("glyphAdvanceRounding")) parts.push("glyphAdvanceRounding");
    element.dataset.duiUnresolved = parts.join(" ");
  };
  const context = document.createElement("canvas").getContext("2d");
  const segmenter = new Intl.Segmenter(undefined, { granularity: "grapheme" });
  const declared = "[data-dui-glyph-advance-rounding]";
  const elements = [root, ...root.querySelectorAll<HTMLElement>(`${declared}, ${declared} *`)];
  for (const element of elements) {
    const style = getComputedStyle(element);
    const rounding = style.getPropertyValue("--dui-glyph-advance-rounding").trim();
    if (rounding !== "device-pixel" && rounding !== "whole") continue;
    const holder =
      element.querySelector<HTMLElement>(":scope > [data-dui-trimmed-edges]") ?? element;
    const texts = [...holder.childNodes].filter(
      (node): node is Text => node.nodeType === Node.TEXT_NODE && (node.textContent ?? "") !== "",
    );
    if (element.querySelector(":scope > [data-dui-rounded-text]")) {
      report(element);
      continue;
    }
    if (texts.length === 0 || !context) continue;
    if (!style.font) {
      report(element);
      continue;
    }
    context.font = style.font;
    const unit = rounding === "whole" ? 1 : 1 / window.devicePixelRatio;
    const advance = (text: string) => context.measureText(text).width;
    const glyphs = texts.map((text) =>
      [...segmenter.segment(text.textContent ?? "")].map((part) => part.segment),
    );
    const shaped = glyphs.some((run) =>
      run.some((glyph, index) => {
        const next = run[index + 1];
        if (next === undefined || /\s/.test(glyph + next)) return false;
        return Math.abs(advance(glyph + next) - advance(glyph) - advance(next)) > 1e-3;
      }),
    );
    if (shaped) {
      report(element);
      continue;
    }
    const spacing = Number.parseFloat(style.letterSpacing) || 0;
    texts.forEach((text, index) => {
      const spans = glyphs[index].map((glyph) => {
        const span = document.createElement("span");
        span.setAttribute("data-dui-glyph", "");
        const own = advance(glyph);
        const rounded = Math.round(own / unit) * unit;
        span.style.letterSpacing = `${spacing + rounded - own}px`;
        span.textContent = glyph;
        return span;
      });
      text.replaceWith(...spans);
    });
  }
}
