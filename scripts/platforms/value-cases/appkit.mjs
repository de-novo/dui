// Values that only AppKit has. A plain table and a label stand for the views that set them.
import { BLUE, WHITE, dp, rect } from "./given.mjs";

const view = (type, frame, facts = [], more = {}) => ({ view: type, facts: [["AppKit.NSView.frame", rect(...frame)], ...facts], ...more });
const HEIGHT = 24;
const row = (at) => view("NSView", [0, at * HEIGHT, 160, HEIGHT]);
/// Three rows without a gap between them, in a table with room for more.
const striped = (height, scene, ground) => ({
  size: [160, height],
  scenes: [scene],
  // A stripe is fainter than the limit of the comparison.
  limit: 3,
  root: view("NSTableView", [0, 0, 160, height], [["AppKit.NSTableView.backgroundColor", ground], ["AppKit.NSTableView.intercellSpacing", { width: dp(0), height: dp(0) }], ["AppKit.NSTableView.usesAlternatingRowBackgroundColors", true]], { children: [0, 1, 2].map(row) }),
});

/// A line of text that is longer than its label by a part of the label's width.
const cut = (width, limit) => ({
  size: [width, 20],
  root: view("NSAttributedString", [0, 0, width, 20], [
    ["AppKit.NSControl.font", { pointSize: dp(17), familyName: { value: "Helvetica Neue" } }],
    ["AppKit.NSTextField.textColor", BLUE],
    ["AppKit.NSTextField.maximumNumberOfLines", 1],
    ["AppKit.NSControl.lineBreakMode", "byTruncatingTail"],
    ["AppKit.NSParagraphStyle.tighteningFactorForTruncation", limit],
  ], { text: "Harbour lights at night" }),
});

/// A slider of a real tree, a quarter along its way.
const slider = (facts, height = 16, more = {}) => ({ size: [160, height], tree: true, root: view("NSSlider", [0, 0, 160, height], facts, { values: { minValue: 0, maxValue: 100, doubleValue: 25 } }), ...more });
const MARKS = ["AppKit.NSSlider.numberOfTickMarks", 5];

export const appkit = {
  "slider-marks": slider([MARKS]),
  "slider-marks-above": slider([MARKS, ["AppKit.NSSlider.tickMarkPosition", "above"]]),
  // AppKit puts a slider in the middle of a frame that is taller than it.
  "slider-tall": slider([], 24, { gap: { of: "dui", what: "dui puts a slider at the top of a frame that is taller than it, and AppKit in the middle." } }),
  "slider-marks-many": slider([["AppKit.NSSlider.numberOfTickMarks", 11]]),
  "table-stripes": striped(72, "light", WHITE),
  "table-stripes-dark": striped(72, "dark", [30, 30, 30, 255]),
  "table-stripes-beyond": striped(132, "light", WHITE),
  "text-tightened": cut(168, 0.2),
  "text-not-tightened": cut(168, 0),
  // The space after "at" fits before the ellipsis, but the next letter does
  // not. AppKit omits that space. A cut inside "night" cannot show this.
  "text-before-space": cut(151, 0),
};
