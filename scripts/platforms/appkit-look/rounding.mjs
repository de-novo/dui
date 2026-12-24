// What AppKit rounds the width of a text up to, by control: `textWidthRounding`.

/// A label is a view of its own and takes whole pixels of the screen: the base of the look.
export const LABEL = "device-pixel";

/// A button is as wide as its title in whole points, with the title in the middle.
const TITLE = { textWidthRounding: "whole", textAlign: "center" };
/// A cell draws its text itself, as wide as it is.
export const CELL = { textWidthRounding: "none" };

const ROUNDING = {
  button: TITLE,
  "toggle-button": TITLE,
  "split-button": TITLE,
  "drop-down-list": CELL,
  "menu-button": CELL,
  "token-field": CELL,
  calendar: CELL,
  "browser-row": CELL,
  "path-control": CELL,
  "date-picker": CELL,
  "date-field": CELL,
  // A step takes whole points for its title, which starts in them.
  "path-item": { textWidthRounding: "whole" },
};

/// The look of a control with the rounding of its texts.
export const rounded = (kind, look) => (ROUNDING[kind] ? { ...look, root: { ...look.root, style: { ...look.root.style, ...ROUNDING[kind] } } } : look);
