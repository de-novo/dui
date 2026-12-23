// Where the pictures of the design before Material 3 are read: as for the newer one, and the
// grounds of the views whose color the older design gives by their state or their height.
import { PROBES as NEWER } from "../android-material-look/probes.mjs";

const at = (x, y) => (shot, one) => {
  const { width, height } = one.geometry.frame;
  return { fill: shot.paint({ x: x(width), y: y(height) }) };
};
const half = (length) => length / 2;
const near = (distance) => () => distance;

/// A ground beside the text on it: above, or at the start.
const above = (distance) => at(half, near(distance));
const beside = at(near(4), half);

export const PROBES = {
  ...NEWER,
  "alert-dialog": above(8),
  badge: (shot, one) => at(half, near(1))(shot, one),
  button: above(9),
  card: above(20),
  chip: (shot, one) => ({ ...NEWER.chip(shot, one), ...above(11)(shot, one) }),
  divider: above(0.5),
  "drop-down-list": NEWER["text-field"],
  menu: above(4),
  "navigation-bar": beside,
  "navigation-rail": beside,
  "segmented-control": (shot, one) => ({ row: shot.runs("x", 10, 0, one.geometry.frame.width) }),
  slider: (shot, one) => ({
    ...NEWER.slider(shot, one),
    ...(one.states.includes("focused") && { halo: shot.paint({ x: 98.5, y: 5 }) }),
  }),
  "snack-bar": beside,
  switch: (shot, one) => ({
    ...NEWER.switch(shot, one),
    // The knob is a picture with its own shade around it; it is read at its middle.
    thumb: shot.paint({ x: one.geometry.frame.width - (one.states.includes("checked") ? 10 : 30), y: 24 }),
    track: shot.paint({ x: one.geometry.frame.width - (one.states.includes("checked") ? 30 : 8), y: 24 }),
  }),
  "tab-bar": beside,
  "time-picker": (shot, one) => ({
    ...NEWER["time-picker"](shot, one),
    // The edge of the keyboard on the button to the other way to choose.
    mode: shot.paint({ x: 27.5, y: 474 }),
  }),
};
