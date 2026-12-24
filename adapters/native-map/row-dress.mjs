// What an app says of the place of a row in a list: the view behind it, and the lines over and
// under it with their color. SwiftUI keeps these on the view of the row, and the list draws them.
import { groundView } from "./grounds.mjs";
import { tintColor } from "./row-labels.mjs";

const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);

/** The arguments that say it, which a section can say for all of its rows. */
export const DRESS = ["listRowBackground", "listRowSeparator", "listRowSeparatorEdges", "listRowSeparatorTint", "listRowSeparatorTintEdges", "separatorStart", "separatorEnd"];

/** What a row says over what its section says for all rows. The edges belong to the value they were
 * said with. */
export function dressIn(around = {}, own) {
  const later = ["listRowSeparator", "listRowSeparatorTint"].filter((name) => own[name] !== undefined).map((name) => `${name}Edges`);
  return { ...Object.fromEntries(Object.entries(around).filter(([name]) => !later.includes(name))), ...own };
}

const EDGES = { all: ["above", "below"], vertical: ["above", "below"], top: ["above"], bottom: ["below"] };

/** The sides of a row that some edges name. `undefined` for an edge that is not known. */
function sidesOf(edges = "all") {
  const sides = [edges].flat().map((edge) => EDGES[lastName(edge)]);
  return sides.every(Boolean) ? [...new Set(sides.flat())] : undefined;
}

/** The colors of the lines over and under a row, by side. `null` is the color of the platform. */
function tintsOf(tint, edges) {
  if (tint == null) return {};
  const [color, sides] = [tintColor(tint), sidesOf(edges)];
  return color && sides && Object.fromEntries(sides.map((side) => [side, color]));
}

/** What these arguments make of a row: a view for the slot `background`, numbers for its lines,
 * their colors by side (`tints`), and the arguments that say nothing known, which stay on the row. */
export function dressOf({ listRowBackground: behind, listRowSeparator: line, listRowSeparatorEdges: edges, separatorStart, separatorEnd, ...given }) {
  const [slots, numbers, unread] = [{}, {}, {}];
  if (behind != null) {
    const view = groundView(behind);
    if (view) slots.background = [view];
    else unread.listRowBackground = behind;
  }
  const sides = sidesOf(edges);
  if (lastName(line) === "hidden" && sides) for (const side of sides) numbers[`no-line-${side}`] = 1;
  else if (line !== undefined && !["automatic", "visible"].includes(lastName(line))) unread.listRowSeparator = line;
  for (const [name, at] of Object.entries({ "line-start": separatorStart, "line-end": separatorEnd })) if (Number.isFinite(at)) numbers[name] = at;
  const { listRowSeparatorTint: tint, listRowSeparatorTintEdges: tinted } = given;
  const tints = tintsOf(tint, tinted);
  if (!tints) unread.listRowSeparatorTint = tint;
  return { slots, numbers, unread, tints: tints ?? {} };
}

/** The rows of a section, each with the color of the line under it: its own, or the one that the
 * next row gives the line over it. */
export function withLineColors(rows) {
  return rows.map(({ tints, ...row }, at) => {
    const color = tints?.below ?? rows[at + 1]?.tints?.above;
    return color ? { ...row, declares: [...(row.declares ?? []), ["rowDividerColor", color]] } : row;
  });
}
