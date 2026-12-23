// Values of Flutter widgets that the model keeps in a different measure.
//
// Facts (BSD-3-Clause): https://github.com/flutter/flutter/blob/master/packages/flutter/lib/src/
// `widgets/scrollbar.dart`, `material/magnifier.dart`, `cupertino/magnifier.dart`,
// `widgets/basic.dart`.
import { dpOf } from "./anchored-boxes.mjs";

const tidy = (n) => Number(n.toFixed(6)) + 0;
const px = (value) => ({ kind: "length", value: tidy(value), unit: "dp" });

/** `RotatedBox.quarterTurns`: any whole number of clockwise quarter turns. */
export function quarterTurns(value, unit) {
  if (unit !== undefined || !Number.isInteger(value)) return;
  return { kind: "number", value: ((value % 4) + 4) % 4 };
}

/** `strokeAlign`, which the model keeps from the inside at -1 to the outside at 1. */
export function strokeAlign(value, unit) {
  return unit === undefined && value >= -1 && value <= 1 ? { kind: "number", value: value + 0 } : undefined;
}

/** One coordinate of an `Offset`, with the distance `plus` that the widget adds. */
export function offsetPart(value, unit, { axis, plus = 0 }) {
  const at = unit === undefined ? dpOf(value?.[axis] ?? value?.[axis === "dx" ? "x" : "y"]) : undefined;
  return at === undefined ? undefined : px(at + plus);
}

const VERTICAL = new Set(["left", "right"]);
const ORIENTATIONS = ["widgets.RawScrollbar", "material.Scrollbar", "widgets.ScrollbarPainter"].map(
  (owner) => `Flutter/${owner}.scrollbarOrientation`,
);
const EDGES = ["top", "right", "bottom", "left"];
function paddingOf(value) {
  if (value === undefined) return { top: 0, right: 0, bottom: 0, left: 0 };
  const sides = Object.fromEntries(EDGES.map((edge) => [edge, dpOf(value?.[edge] ?? 0)]));
  return Object.values(sides).includes(undefined) ? undefined : sides;
}

// A scrollbar keeps `crossAxisMargin` from the edge it runs along and `mainAxisMargin` from
// both its ends, each on top of its padding.
function scrollbarMargins(entries) {
  const parts = Object.fromEntries(entries.map(({ fact, rule }) => [rule.part, fact]));
  const { siblings, direction } = entries[0].fact;
  const edge = siblings(ORIENTATIONS)?.value;
  const length = (fact) => (fact === undefined ? 0 : fact.unit === "dp" ? fact.value : undefined);
  const [cross, main, padding] = [length(parts.cross), length(parts.main), paddingOf(parts.padding?.value)];
  if (!EDGES.includes(edge) || !Number.isFinite(cross) || !Number.isFinite(main) || !padding) return;
  const ends = VERTICAL.has(edge) ? ["top", "bottom"] : ["left", "right"];
  const insets = { [edge]: cross + padding[edge], ...Object.fromEntries(ends.map((end) => [end, main + padding[end]])) };
  const known = direction === "ltr" || direction === "rtl";
  const turned = "left" in insets || "right" in insets;
  if (turned && !known && insets.left !== insets.right) return;
  const START = direction === "rtl" ? "right" : "left";
  const name = (side) => (side === "top" ? "Top" : side === "bottom" ? "Bottom" : side === START ? "Start" : "End");
  return Object.entries(insets).map(([side, value]) => ({ property: "scrollbarInset" + name(side), value: px(value) }));
}

export const OPEN_FLUTTER_GROUPS = {
  scrollbarMargins: [scrollbarMargins, "The margins of a scrollbar need its orientation and, for left or right, the text direction"],
};
export const OPEN_FLUTTER_KINDS = { quarterTurns, strokeAlign, offsetPart };
