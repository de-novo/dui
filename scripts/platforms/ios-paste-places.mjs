// Where the buttons that paste stand on the page of ios-panels-host that shows them all
// (PasteButtons.swift), in points from the corner of each.
const HEIGHT = 34.3333;
const WIDTHS = { whole: 87.3333, icon: 41, label: 66.3333 };
const place = (row, width, more) => ({
  kind: "paste-button", screen: "paste-buttons", frame: { x: 40, y: 100 + 80 * row, width, height: HEIGHT }, margin: 8, window: [-7, -7],
  points: { fill: [width / 2, 3] }, ...more,
});
const icon = (x) => ({ marks: { icon: [x - 1, 7, 15, 21] } });
const UPRIGHT = 58.6667;
/// The same on the page with what an application sets besides.
const set = (row, width, more) => ({ ...place(row, width, more), screen: "paste-buttons-set" });

export const PASTE_PLACES = {
  "paste-button": place(0, WIDTHS.whole, { ...icon(13.33), words: { label: [33, 7, 45, 20] }, numbers: { square: 1 } }),
  "paste-button-icon": place(1, WIDTHS.icon, { ...icon(13.67), numbers: { square: 1, "icon-only": 1 } }),
  "paste-button-label": place(2, WIDTHS.label, { words: { label: [11, 7, 45, 20] }, numbers: { square: 1, "label-only": 1 } }),
  "paste-button-small": place(3, WIDTHS.whole, { numbers: { "small-corners": 1 } }),
  "paste-button-medium": place(4, WIDTHS.whole, {}),
  "paste-button-large": place(5, WIDTHS.whole, { numbers: { "large-corners": 1 } }),
  "paste-button-capsule": place(7, WIDTHS.whole, { numbers: { capsule: 1 } }),
  "paste-button-disabled": set(0, WIDTHS.whole, { states: ["disabled"] }),
  "paste-button-color": set(1, WIDTHS.whole, { given: { background: "#008080" } }),
  // SwiftUI does not make the width of the words a whole number of pixels.
  "paste-button-tint": place(6, WIDTHS.whole, { frame: { x: 176.6667, y: 580, width: 86.6667, height: HEIGHT }, given: { accentColor: "#008080" } }),
  "paste-button-colors": set(2, WIDTHS.whole, { given: { background: "#ffdd00", color: "#000000" } }),
  "paste-button-radius": set(3, WIDTHS.whole, { numbers: { square: 1, radius: 10 } }),
  "paste-button-trailing": set(4, WIDTHS.whole, { variant: "trailing" }),
  "paste-button-top": set(5, WIDTHS.label, { variant: "top", frame: { x: 40, y: 500, width: WIDTHS.label, height: UPRIGHT } }),
  "paste-button-bottom": set(6, WIDTHS.label, { variant: "bottom", frame: { x: 40, y: 580, width: WIDTHS.label, height: UPRIGHT } }),
};
