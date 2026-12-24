// The room that the corners of a window and its buttons take from the sides of a view
// (`RectangleCornerInsets` of SwiftUI). Measured on macOS 26.5: a side keeps clear of the larger
// one of its two corners, by their widths at the leading and trailing side and by their heights at
// the top and the bottom.
import { typed } from "./value-types.mjs";

const SIDES = {
  top: ["topLeading", "topTrailing", "height"],
  leading: ["topLeading", "bottomLeading", "width"],
  bottom: ["bottomLeading", "bottomTrailing", "height"],
  trailing: ["topTrailing", "bottomTrailing", "width"],
};
const GROUPS = { all: Object.keys(SIDES), horizontal: ["leading", "trailing"], vertical: ["top", "bottom"] };

const isObject = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
/** A value without the wrappers of a recorded argument. */
const plain = (value) => (isObject(value) && "value" in value ? plain(value.value) : value);
const wordOf = (value) => (typeof value === "string" ? value.split(".").at(-1) : typeof value?.api === "string" ? wordOf(value.api) : value);

/** The sides that a set of edges names, or nothing when one of them is not known. */
function sidesOf(edges = "all") {
  const names = [plain(edges)].flat().map((edge) => wordOf(plain(edge)));
  const sides = names.flatMap((name) => GROUPS[name] ?? name);
  return sides.every((side) => Object.hasOwn(SIDES, side)) ? sides : undefined;
}

/** How far each side of `edges` stays away from the corners, or nothing without their sizes. */
export function clearOf(corners, edges) {
  const sides = sidesOf(edges);
  const given = plain(corners);
  const sizes = isObject(given?.args) ? given.args : given;
  if (!sides || !isObject(sizes)) return;
  const size = (corner, length) => (sizes[corner] === undefined ? 0 : plain(plain(sizes[corner])?.[length]));
  const room = Object.entries(SIDES).map(([side, [one, two, length]]) => [side, sides.includes(side) ? Math.max(size(one, length), size(two, length)) : 0]);
  return room.every(([, value]) => Number.isFinite(value)) ? Object.fromEntries(room) : undefined;
}

export const CORNER_RECIPES = {
  /** `EdgeInsets.inset(by:edges:)`: each side of the insets grows by its room. */
  insetByCorners({ self, by, edges }) {
    const room = clearOf(by, edges);
    const sides = plain(self);
    if (!room || !isObject(sides)) return;
    const grown = Object.entries(room).map(([side, more]) => [side, { value: plain(sides[side] ?? 0) + more, unit: "dp" }]);
    return grown.every(([, { value }]) => Number.isFinite(value)) ? typed("insets", Object.fromEntries(grown)) : undefined;
  },
};
