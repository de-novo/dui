// The height of a line of text in a look of an Apple toolkit. A label is higher than the ascent and
// descent of its font, and its text stands at the top of it. A look that names a font size without
// a height would center the bare line instead, half a point too low.

/// Every label among the parts of a case: what has a font and a frame.
function labelsIn(value) {
  if (!value || typeof value !== "object") return [];
  if (!Array.isArray(value) && value.font?.pointSize && value.frame) return [value];
  return Object.values(value).flatMap(labelsIn);
}

/// How high a label with one line is, by font size: the height that most labels of the cases have.
export function labelHeights(cases) {
  const seen = {};
  for (const { font, frame } of labelsIn(Object.values(cases).map(({ parts }) => parts ?? null))) {
    // Less than the font needs is a label that something scales.
    if (frame.height < font.pointSize) continue;
    const counts = (seen[font.pointSize] ??= {});
    counts[frame.height] = (counts[frame.height] ?? 0) + 1;
  }
  const most = (counts) => Number(Object.entries(counts).sort(([, a], [, b]) => b - a)[0][0]);
  return Object.fromEntries(Object.entries(seen).map(([size, counts]) => [size, most(counts)]));
}

/// The height of a line as a share of the font size, so that a text of the app in another size
/// has its own. A size that no label has keeps the bare line of the font.
export const lineOf = (size, heights) => (heights[size] ? { lineHeight: { kind: "number", value: Math.round((heights[size] / size) * 1e6) / 1e6 } } : { lineHeight: "normal" });

/// The part with what `of` gives for every font size that it names. What a style says itself stays.
export function typeset(part, of) {
  const add = (style) => (typeof style?.fontSize === "number" ? { ...of(style.fontSize), ...style } : style);
  const out = { ...part };
  if (part.style) out.style = add(part.style);
  if (part.when) out.when = part.when.map((one) => (one.style ? { ...one, style: add(one.style) } : one));
  if (part.parts) out.parts = part.parts.map((child) => typeset(child, of));
  return out;
}
