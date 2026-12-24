// Where the pictures of the popovers of iOS are read (ios-panels-host/Popovers.swift), in points from
// the corner of the bubble with its arrow, which ends at the view that it points at.
const PAGE = { light: "#ffffff", dark: "#000000" };
/// How large the application wants the panel.
const SIZE = { width: 200, height: 120 };
/// What stands in the bubble of the host, from the corner of its panel. The view of the application
/// also lies behind an arrow over it, which its safe area leaves out, and the host counts from there.
const inside = (top) => ({ at: [20, 41.83 - top], kind: "text-label", slots: { content: ["Inside"] } });
/// A bubble whose panel begins `top` points under its corner.
const popover = (y, top, more = {}) => ({
  kind: "popover", frame: { x: 101, y, width: 200, height: 133 }, page: PAGE, given: SIZE, slots: { content: [inside(top)] },
  points: { surface: [100, top + 90], "rim.0": [50, top + 0.17], "rim.1": [50, top + 0.5], "rim.2": [50, top + 0.83] }, words: { inside: [16, 40, 60, 24] },
  ...more,
});

export const POPOVER_PLACES = {
  popover: popover(267, 0),
  "popover-below": popover(440, 13, { screen: "popover-up", variant: "below" }),
  "popover-color": popover(440, 13, { variant: "below", given: { ...SIZE, background: "#3366ff" } }),
};
