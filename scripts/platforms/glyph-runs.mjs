// Text that the application places itself with TextKit 1: `NSLayoutManager.drawGlyphs`,
// `drawBackground` and what they call. The recorder writes what the layout manager has when it
// draws:
//   { runs: [{ text, x, y (baseline), font, paint }], boxes: [{ rect, paint }],
//     pictures: [{ asset, rect }], lines: [{ rect, paint }] }
// `runs` are the glyphs that stand side by side with one look, or single ones where the
// application moves or replaces them; a glyph with another shape than its character is the
// character that the font shows like that. `boxes` lie under the text, `lines` (underlines and
// what strikes through) over it, each as it is drawn. What a method such as `setLocation`,
// `setLineFragmentRect` or `setGlyphs` changes is in the places and characters of the runs.
// Measured by scripts/platforms/uikit-text-calls.swift: UIKit draws the same pixels from these.
const PARTS = ["runs", "boxes", "pictures", "lines"];

/** The commands of the parts in the order in which TextKit paints them. `draw` has the converter's
 * own `text`, `image` and `rect`. */
export function glyphRunCommands(value, { text, image, rect, unsupported }) {
  if (!PARTS.some((part) => Array.isArray(value[part]))) return [unsupported("glyphs", "the places of the glyphs were not recorded")];
  const of = (part, draw) => (value[part] ?? []).flatMap(draw);
  return [...of("boxes", rect), ...of("runs", text), ...of("pictures", image), ...of("lines", rect)];
}
