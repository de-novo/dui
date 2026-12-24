// A group with `layoutMode="opticalBounds"` lays its views out by their optical bounds: the size
// a layout gives a view is that of its bounds, and the drawing around them, which the background
// says (`opticalInset*`), comes on top. The insets of the group are the largest of its views,
// and all its views move by those at the start and the top (measured with layoutlib, Android 17).
// https://developer.android.com/reference/android/view/ViewGroup#setLayoutMode(int)
const SIDES = ["Start", "Top", "End", "Bottom"];
const REASON = "The optical bounds of the views move them further than the padding of the group allows";

export const isOptical = (element) => element?.literals.layoutMode === "opticalBounds";

const last = (style, property) => style.findLast((one) => one.property === property);
const dp = (style, property) => {
  const value = last(style, property)?.value;
  return value?.kind === "length" && value.unit === "dp" ? value.value : 0;
};

function widen(style, property, by) {
  const own = last(style, property);
  if (by && own?.value.kind === "length" && own.value.unit === "dp")
    style.push({ ...own, value: { ...own.value, value: own.value.value + by } });
}

/// Moves the padding of a group so that its views stand where their optical bounds put them.
function moveViews({ style, unresolvedStyle }, from, insets) {
  for (const [near, far] of [["Start", "End"], ["Top", "Bottom"]]) {
    const by = insets[near];
    if (!by) continue;
    const [before, after] = [dp(style, `padding${near}`) + by, dp(style, `padding${far}`) - by];
    if (after < 0) unresolvedStyle.push({ ...from, reason: REASON });
    const value = (length) => ({ kind: "length", value: Math.max(length, 0), unit: "dp" });
    style.push({ property: `padding${near}`, from, value: value(before) }, { property: `padding${far}`, from, value: value(after) });
  }
}

/// Applies the optical bounds to the converted `styles` of `elements`, parents before children.
export function layOutOptically(elements, styles) {
  for (let at = elements.length - 1; at >= 0; at -= 1) {
    const [element, converted] = [elements[at], styles[at]];
    const inside = isOptical(elements[element.parent]);
    if (isOptical(element)) {
      const views = styles.filter((_, other) => elements[other].parent === at);
      const insets = Object.fromEntries(SIDES.map((side) => [side, Math.max(0, ...views.map(({ style }) => dp(style, `opticalInset${side}`)))]));
      moveViews(converted, element.opening, insets);
      if (inside)
        for (const side of SIDES)
          converted.style.push({ property: `opticalInset${side}`, from: element.opening, value: { kind: "length", value: insets[side], unit: "dp" } });
    } else if (inside) {
      const sum = (near, far) => dp(converted.style, `opticalInset${near}`) + dp(converted.style, `opticalInset${far}`);
      widen(converted.style, "width", sum("Start", "End"));
      widen(converted.style, "height", sum("Top", "Bottom"));
    }
  }
}
