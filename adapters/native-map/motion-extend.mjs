// The edges of an Android window that go on past it while it slides (`<extend>` in an animation
// resource): keyframes of the filter `edgeExtend` (source model §6).
import { gap, isRecord } from "./motion-table.mjs";

const SIDES = { top: "height", right: "width", bottom: "height", left: "width" };

/** The track of an extension. `read` gives an attribute as pixels or as a fraction of the
 * window, whose size is `size`. An edge never moves inward. */
export function extendTracks({ read, size }) {
  const operation = (end) => {
    const length = ([side, along]) => {
      const value = read(end + "Extend" + side[0].toUpperCase() + side.slice(1)) ?? 0;
      if (isRecord(value) && value.unit) return [side, { value: Math.max(value.value, 0), unit: value.unit }];
      const pixels = isRecord(value) ? value.fraction * (size?.[along] ?? gap("The size of the window is not known")) : value;
      return [side, { value: Math.max(pixels, 0), unit: "px" }];
    };
    return { kind: "edgeExtend", ...Object.fromEntries(Object.entries(SIDES).map(length)) };
  };
  return [{ property: "filter", keyframes: ["from", "to"].map((end, offset) => ({ offset, value: { kind: "filters", operations: [operation(end)] } })) }];
}
