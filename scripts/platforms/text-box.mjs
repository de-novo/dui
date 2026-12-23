// Text the platform's text system lays out inside a drawing: Compose `drawText` and
// `Paragraph.paint`, `NSString` and `NSAttributedString` `draw(at:)` and `draw(in:)`,
// label and field `drawText(in:)`, TextKit 2 fragments and SwiftUI
// `GraphicsContext.draw(_:in:)` and `draw(_:at:anchor:)` of a `Text`. The recorder writes
// one fact per call (docs/en/source-model.md, Drawings):
//   { text, rect | point, anchor: { x, y } (unit point, default top left), font:
//     { families, size, weight, italic }, paint, lineHeight, align, rightToLeft,
//     maxLines, range }
// A `rect` gives the box the lines wrap in and are clipped to; a `point` draws the lines
// unwrapped. `range` paints only the characters from its first to before its second UTF-16
// offset, where the whole text puts them (Compose `fillPathForRange`). dui-layout breaks the lines with the page's measurer.

const ALIGNS = new Set(["start", "end", "left", "right", "center"]);

/** The `textBox` command of a recorded text draw, or the reason there is none. */
export function textBoxCommands(v, { paintOf, strokeOf, unsupported }) {
  const paint = paintOf(v.paint ?? {});
  if (typeof paint === "string") return [unsupported("paint", paint)];
  const font = v.font ?? {};
  if (!Array.isArray(font.families) || !Number.isFinite(font.size))
    return [unsupported("textBox", "the text's font was not recorded")];
  if (typeof v.text !== "string")
    return [
      unsupported("textBox", "the text was not recorded as a plain string"),
    ];
  const place = placement(v);
  if (!place)
    return [
      unsupported("textBox", "the text's rectangle or point was not recorded"),
    ];
  const align = v.align ?? "start";
  if (!ALIGNS.has(align))
    return [unsupported("textBox", `the alignment ${align} is not modeled`)];
  return [
    {
      op: "textBox",
      text: v.text,
      ...place,
      font: {
        families: font.families,
        size: font.size,
        weight: font.weight ?? 400,
        italic: !!font.italic,
      },
      ...(Number.isFinite(v.lineHeight) ? { lineHeight: v.lineHeight } : {}),
      align,
      rightToLeft: !!v.rightToLeft,
      paint,
      ...(v.paint?.style === "stroke" ? { stroke: strokeOf(v.paint) } : {}),
      ...(v.range ? { range: v.range } : {}),
      ...(Number.isInteger(v.maxLines) && v.maxLines > 0
        ? { maxLines: v.maxLines }
        : {}),
    },
  ];
}

function placement(v) {
  const anchor = [v.anchor?.x ?? 0, v.anchor?.y ?? 0];
  if (v.rect) {
    const { left, top, right, bottom } = v.rect;
    if (![left, top, right, bottom].every(Number.isFinite)) return undefined;
    return {
      x: left + anchor[0] * (right - left),
      y: top + anchor[1] * (bottom - top),
      width: right - left,
      height: bottom - top,
      anchor,
    };
  }
  if (v.point && Number.isFinite(v.point.x) && Number.isFinite(v.point.y))
    return { x: v.point.x, y: v.point.y, anchor };
  return undefined;
}
