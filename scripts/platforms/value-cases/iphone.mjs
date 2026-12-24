// The cases that an iPhone draws: every case of UIKit again and the materials, which are its
// own. The known differences are other ones than under Mac Catalyst.
import { BARS } from "./controls.mjs";
import { materials } from "./materials.mjs";
import { popovers } from "./popovers.mjs";

const FONT = "The system font of an iPhone reaches 0.952 of its size over the baseline and 0.241 under it, and the one of a Mac, with which dui draws, 0.967 and 0.211.";
const LABEL = "An iPhone puts the baseline of a label on a whole point, and dui on the device pixel under its place.";
const differences = [
  [FONT, ["text-style-title", "text-style-tight", "text-style-loose", "text-scale-secondary", "text-scaled-space", "text-scaled-cut", "text-fitted-cut", "text-fitted-center"]],
  [FONT, ["space-first", "space-second", "space-ranks", "redacted-unmarked"]],
  ["dui does not draw the dark upper edge of pressed letters.", ["text-letterpress"]],
  [LABEL, ["constraint-hugging", "constraint-hugging-last", "constraint-resistance", "constraint-resistance-last", "constraint-glyph-start", "constraint-wrapped", "constraint-baseline", "constraint-last-baseline"]],
  ["The line through words is one point thick on an iPhone and one and a half in dui.", ["text-struck-words"]],
  [BARS.what, ["redacted-lines"]],
];
const gaps = Object.fromEntries(differences.flatMap(([what, names]) => names.map((name) => [name, { of: "dui", what }])));

/// The cases of an iPhone, from those of UIKit: each with its own known difference or none.
export function iphone(uikit) {
  const known = ([name, one]) => {
    const { gap: ofCatalyst, ...rest } = one;
    return [name, gaps[name] ? { ...rest, gap: gaps[name] } : ofCatalyst ? rest : one];
  };
  return Object.fromEntries(Object.entries({ ...uikit, ...materials, ...popovers }).map(known));
}
