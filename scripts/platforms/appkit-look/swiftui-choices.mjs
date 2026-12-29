// The checkbox, the switch and the toggle button of SwiftUI on macOS, where they differ from the
// controls of AppKit that draw them: the words stand closer to the box, or before the switch.
import { round, sized } from "../../../target/look-tools/look-facts.cjs";

/// The variant that a toggle of SwiftUI has.
export const SWIFTUI = "variant:swiftui";

/// What SwiftUI fits into: the frame of the hosting view ends in whole points.
const fits = (facts, id) => facts.case(id).geometry.fittingSize;

/// How wide the words of the hosted toggles are, from a toggle button, whose room around its title
/// AppKit answers.
function wordsWidth(facts, size) {
  const { cellSize, titleRect } = facts.cell(`toggle-button-${size}`);
  return fits(facts, `toggle-button.swiftui-off-swiftui-${size}`).width - (cellSize.width - titleRect.width);
}

/// The gap between the words of a hosted toggle and its box or track.
export const gapOf = (facts, id, size, width) => round(fits(facts, id).width - wordsWidth(facts, size) - width);

/// How high a toggle button of SwiftUI is, which leaves less room around the smallest words.
export function toggleHeights(facts) {
  const { regular, entries } = sized((size) => ({ height: fits(facts, `toggle-button.swiftui-off-swiftui-${size}`).height }));
  return [{ if: [SWIFTUI], style: regular }, ...entries.map((entry) => ({ if: [SWIFTUI, ...entry.if], style: entry.style }))];
}

/// The room of a checkbox and the place of its box, as `when` entries of the row and of the box.
export function checkboxRoom(facts, boxOf) {
  const id = (size) => `checkbox.swiftui-swiftui-${size}-checked`;
  const entries = (style) => {
    const { regular, entries } = sized(style);
    return [{ if: [SWIFTUI], style: regular }, ...entries.map((entry) => ({ if: [SWIFTUI, ...entry.if], style: entry.style }))];
  };
  return {
    row: entries((size) => ({ height: fits(facts, id(size)).height, gap: gapOf(facts, id(size), size, boxOf(size)) })),
    box: entries((size) => ({ marginTop: facts.probe(id(size), "shape").y })),
  };
}
