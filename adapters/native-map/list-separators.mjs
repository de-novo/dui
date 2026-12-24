// What the separator configuration of a list layout of UIKit says of the lines of all of its cells.
// Without a word of the app every cell has a line under it, except the last one of a section with a
// ground of its own.
const VISIBILITIES = ["automatic", "visible", "hidden"];
const KNOWN = ["listAppearance", "topSeparatorVisibility", "bottomSeparatorVisibility", "bottomSeparatorInsets"];
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);

/** The numbers of each cell under such a layout, and whether it has the lines that its place gives
 * it. `undefined` for a configuration that says something else. */
export function cellLines({ arguments: given = {} } = {}) {
  const [top, bottom] = ["topSeparatorVisibility", "bottomSeparatorVisibility"].map((name) => lastName(given[name] ?? "automatic"));
  const insets = given.bottomSeparatorInsets;
  if (!Object.keys(given).every((name) => KNOWN.includes(name)) || ![top, bottom].every((one) => VISIBILITIES.includes(one))) return;
  if (insets !== undefined && lastName(insets) !== "automaticInsets") return;
  const numbers = {
    cell: 1,
    ...(top === "visible" ? { "line-above": 1 } : {}),
    ...(bottom === "visible" ? { "line-last": 1 } : {}),
    ...(bottom === "hidden" ? { "no-line-below": 1 } : {}),
  };
  return { numbers, isLined: bottom !== "hidden" };
}

/** The numbers of a cell at its place in the table, with those of the layout. */
export function withCellLines({ line, ...numbers }, lines) {
  return { ...numbers, ...(line && lines.isLined ? { line } : {}), ...lines.numbers };
}
