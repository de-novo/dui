// Content that a widget shows over the screen or next to itself: a dialog, a sheet, a drawer,
// a tooltip, a bar at an edge. The place is a box of its own around the content, in declarations of the model.

const SIDES = ["top", "right", "bottom", "left"];
const fill = [["position", "fixed"], ...SIDES.map((side) => [side, 0]), ["display", "flex"]];
const PLACES = {
  // Over the screen, with the content at one of its places.
  center: [...fill, ["alignItems", "center"], ["justifyContent", "center"]],
  bottom: [...fill, ["alignItems", "end"], ["justifyContent", "center"]],
  start: [...fill, ["alignItems", "stretch"], ["justifyContent", "start"]],
  screen: [...fill, ["alignItems", "stretch"], ["justifyContent", "stretch"]],
  // Next to the widget that it belongs to, which is the box around it.
  above: [["position", "absolute"], ["bottom", "100%"], ["left", 0]],
  below: [["position", "absolute"], ["top", "100%"], ["left", 0]],
};
export const OVERLAY_PLACES = Object.keys(PLACES);

/** The box at `place` that holds `items`. */
export const overlay = (place, items) => ({ type: "overlay", declares: PLACES[place], children: items });

// The edges a bar can stand at: the direction of the box, and whether the bar comes first.
const EDGES = { top: ["column", true], bottom: ["column", false], leading: ["row", true], trailing: ["row", false] };
const ALIGNED = { top: "start", leading: "start", center: "center", bottom: "end", trailing: "end", fill: "stretch" };

/** A view and the bar that takes room from it at one of its edges, `gap` points away.
 * `undefined` for an edge or an alignment that is not one of the names. */
export function beside(view, bar, { edge, alignment = "center", gap }) {
  const [direction, first] = EDGES[edge] ?? [];
  const aligned = ALIGNED[alignment];
  if (!direction || !aligned || !Number.isFinite(gap)) return;
  const room = { type: "room", declares: [["grow", 1], ["shrink", 1], [direction === "row" ? "minWidth" : "minHeight", 0]], children: [view] };
  const held = { type: "bar", declares: [["alignSelf", aligned]], children: bar };
  const declares = [["display", "flex"], ["direction", direction], ["gap", gap]];
  return { type: "beside", declares, children: first ? [held, room] : [room, held] };
}

/** Whether the content of an overlay needs its widget as the box it is placed in. */
export const isAnchored = (place) => PLACES[place][0][1] === "absolute";
