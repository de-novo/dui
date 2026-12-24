// The cases that an iPhone draws: every case of UIKit again and the materials, which are its
// own. The known differences are other ones than under Mac Catalyst.
import { BARS } from "./controls.mjs";
import { materials } from "./materials.mjs";
import { popovers } from "./popovers.mjs";

const PLACES = "dui rounds the ascent and the descent of a font to whole points, as Mac Catalyst does. An iPhone puts a baseline and the end of a label on a device pixel.";
const differences = [
  [PLACES, ["text-style-title", "text-style-loose", "text-scale-secondary", "text-marks-invisible", "text-marks-control", "text-no-leading", "text-underlined-words", "text-struck-words"]],
  [PLACES, ["text-clipped-last", "text-clipped-last-rtl", "text-wrapped-last", "text-clipped-paragraph-right", "text-clipped-container"]],
  ["dui does not draw the dark upper edge of pressed letters.", ["text-letterpress"]],
  [PLACES, ["text-cut-tail", "space-first", "constraint-hugging", "constraint-hugging-last", "constraint-resistance", "constraint-resistance-last", "constraint-glyph-start", "constraint-wrapped", "constraint-baseline", "constraint-last-baseline"]],
  [BARS.what, ["redacted-lines"]],
  [PLACES, ["redacted-unmarked"]],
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
