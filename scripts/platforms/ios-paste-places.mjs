// Where the buttons that paste stand on the page of ios-panels-host that shows them all
// (PasteButtons.swift), in points from the corner of each.
const HEIGHT = 34.3333;
const WIDTHS = { whole: 87.3333, icon: 41, label: 66.3333 };
const place = (row, width, more) => ({
  kind: "paste-button", screen: "paste-buttons", frame: { x: 40, y: 100 + 80 * row, width, height: HEIGHT }, margin: 8, window: [-7, -7],
  points: { fill: [width / 2, 3] }, ...more,
});
const icon = (x) => ({ marks: { icon: [x - 1, 7, 15, 21] } });

export const PASTE_PLACES = {
  "paste-button": place(0, WIDTHS.whole, { ...icon(13.33), words: { label: [33, 7, 45, 20] } }),
  "paste-button-icon": place(1, WIDTHS.icon, { ...icon(13.67), numbers: { "icon-only": 1 } }),
  "paste-button-label": place(2, WIDTHS.label, { words: { label: [11, 7, 45, 20] }, numbers: { "label-only": 1 } }),
  "paste-button-small": place(3, WIDTHS.whole, { numbers: { "small-corners": 1 } }),
  "paste-button-medium": place(4, WIDTHS.whole, { numbers: { "medium-corners": 1 } }),
  "paste-button-large": place(5, WIDTHS.whole, { numbers: { "large-corners": 1 } }),
  "paste-button-fixed": place(6, WIDTHS.whole, { numbers: { "fixed-corners": 1 } }),
  "paste-button-capsule": place(7, WIDTHS.whole, { numbers: { capsule: 1 } }),
};
