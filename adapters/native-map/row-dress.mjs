// What an app says of the place of a row in a list: the view behind it, and the lines over and
// under it. SwiftUI keeps these on the view of the row, and the list draws them.
import { tintColor } from "./row-labels.mjs";

const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";

/** The arguments that say it, which a section can say for all of its rows. */
export const DRESS = ["listRowBackground", "listRowSeparator", "listRowSeparatorEdges", "separatorStart", "separatorEnd"];

/** A color as a view that fills its place. */
const filled = (color) => ({ type: "SwiftUICore.Color", declares: [["width", "100%"], ["height", "100%"], ["background", color]] });

/** The view behind a row. `undefined` for one that is not understood. */
function ground(value) {
  if (isNode(value) && !tintColor(value)) return value;
  const color = tintColor(value);
  return color && filled(color);
}

const EDGES = { all: ["above", "below"], vertical: ["above", "below"], top: ["above"], bottom: ["below"] };

/** What these arguments make of a row: a view for the slot `background`, numbers for its lines, and
 * the arguments that say nothing known, which stay on the row. */
export function dressOf({ listRowBackground: behind, listRowSeparator: line, listRowSeparatorEdges: edges = "all", separatorStart, separatorEnd }) {
  const [slots, numbers, unread] = [{}, {}, {}];
  if (behind != null) {
    const view = ground(behind);
    if (view) slots.background = [view];
    else unread.listRowBackground = behind;
  }
  const sides = [edges].flat().map((edge) => EDGES[lastName(edge)]);
  if (lastName(line) === "hidden" && sides.every(Boolean)) for (const side of sides.flat()) numbers[`no-line-${side}`] = 1;
  else if (line !== undefined && !["automatic", "visible"].includes(lastName(line))) unread.listRowSeparator = line;
  for (const [name, at] of Object.entries({ "line-start": separatorStart, "line-end": separatorEnd })) if (Number.isFinite(at)) numbers[name] = at;
  return { slots, numbers, unread };
}
