// The cases that an iPhone draws: every case of UIKit again and the materials, which are its
// own. The known differences are other ones than under Mac Catalyst.
import { BARS } from "./controls.mjs";
import { materials } from "./materials.mjs";

const PLACES = "dui rounds the ascent and the descent of a font to whole points, as Mac Catalyst does. An iPhone puts a baseline and the end of a label on a device pixel.";
const LETTERS = "The look has the capsule and the spacing of letters of Mac Catalyst. An iPhone sets a button narrower, and its capsule turns into the straight edge without a corner.";
const known = [
  [PLACES, ["text-style-title", "text-style-loose", "text-scale-secondary", "text-marks-invisible", "text-marks-control", "text-no-leading", "text-underlined-words", "text-struck-words"]],
  ["dui does not draw the dark upper edge of pressed letters.", ["text-letterpress"]],
  [PLACES, ["text-cut-tail", "space-first", "constraint-hugging", "constraint-hugging-last", "constraint-resistance", "constraint-resistance-last", "constraint-glyph-start", "constraint-wrapped", "constraint-baseline", "constraint-last-baseline"]],
  ["The look has the accent color of a Mac for a switch that is on. An iPhone has its green.", ["control-switch-thumb"]],
  [LETTERS, ["control-size-mini", "control-size-small", "control-size-regular", "control-size-large", "control-size-extra-large", "control-size-around"]],
  [BARS.what, ["redacted-lines"]],
  [PLACES, ["redacted-unmarked"]],
];
const gaps = Object.fromEntries(known.flatMap(([what, names]) => names.map((name) => [name, { of: "dui", what }])));

/// The cases of an iPhone, from those of UIKit.
export const iphone = (uikit) =>
  Object.fromEntries(Object.entries({ ...uikit, ...materials }).map(([name, { gap: _, ...one }]) => [name, gaps[name] ? { ...one, gap: gaps[name] } : one]));
