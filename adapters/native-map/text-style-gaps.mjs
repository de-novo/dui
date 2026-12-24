// The gap that a text style of Apple puts between two lines.
//
// The system font has none in its file. Each text style has the room between two baselines
// instead, such as 22 points of `body`, and `leading` is what the font leaves of it
// (`UIFont.leading`, measured in every text style). The phone's own cut of the font is higher
// and its `leading` smaller, for the same baselines. The model holds the gap over the font that
// macOS has. `UILabel` and SwiftUI keep it between lines, and leave it out above and below them.
const length = (value) => ({ value: Number(value.toFixed(4)), unit: "dp" });

/** Ascent and descent together of each design, as a part of the size. */
const LINE = { default: 1.177734, monospaced: 1.177734, rounded: 1.177734, serif: 1.193359 };
/** These two have no loose form, on macOS and in UIKit. */
const NEVER_LOOSE = ["subheadline", "footnote"];

/** The gap of a text style with these measured sizes. */
export function styleGap({ size, lineHeight = size * LINE.default, leading }, design = "default") {
  return Number.isFinite(leading) && LINE[design] ? length(lineHeight + leading - size * LINE[design]) : undefined;
}

/** `Font.leading(_:)` of a text style: two points less or more. */
export function gapWith(gap, style, variant) {
  const steps = { standard: 0, tight: -2, loose: NEVER_LOOSE.includes(style) ? 0 : 2 };
  return gap && Object.hasOwn(steps, variant ?? "") ? length(gap.value + steps[variant]) : undefined;
}

/** The gap of the same style at another size grows with it. */
export const gapAt = (gap, factor) => gap && length(gap.value * factor);

/** `fontLeading`: a gap, or the word for a variant of a font that is not known. */
export function fontLeading(value, unit) {
  if (unit === "dp" && Number.isFinite(value)) return { kind: "length", value, unit };
  return unit === undefined && ["standard", "tight", "loose"].includes(value) ? { kind: "keyword", value } : undefined;
}
