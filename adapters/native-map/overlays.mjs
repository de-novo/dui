// Content that a widget shows over the screen or next to itself: a dialog, a sheet, a drawer,
// a tooltip. The place is a box of its own around the content, in declarations of the model.

const SIDES = ["top", "right", "bottom", "left"];
const fill = [["position", "fixed"], ...SIDES.map((side) => [side, 0]), ["display", "flex"]];
const PLACES = {
  // Over the screen, with the content at one of its places.
  center: [...fill, ["alignItems", "center"], ["justifyContent", "center"]],
  bottom: [...fill, ["alignItems", "flex-end"], ["justifyContent", "center"]],
  start: [...fill, ["alignItems", "stretch"], ["justifyContent", "flex-start"]],
  screen: [...fill, ["alignItems", "stretch"], ["justifyContent", "stretch"]],
  // Next to the widget that it belongs to, which is the box around it.
  above: [["position", "absolute"], ["bottom", "100%"], ["left", 0]],
  below: [["position", "absolute"], ["top", "100%"], ["left", 0]],
};
export const OVERLAY_PLACES = Object.keys(PLACES);

/** The box at `place` that holds `items`. */
export const overlay = (place, items) => ({ type: "overlay", declares: PLACES[place], children: items });

/** Whether the content of an overlay needs its widget as the box it is placed in. */
export const isAnchored = (place) => PLACES[place][0][1] === "absolute";
