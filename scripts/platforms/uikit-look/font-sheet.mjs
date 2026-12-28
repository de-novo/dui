// The panel of fonts (UIFontPickerViewController): a search field over the fonts of the system,
// each written in itself.
import { round } from "../../../target/look-tools/look-facts.cjs";
import { magnifier } from "../shapes.mjs";
import { apart, placed } from "./shared.mjs";
import { bent, floats, rim, sheetHeader, wide, words } from "./sheets.mjs";

const ID = "font-picker";
/// The families that iOS 26 brings with it, in the order of the panel, as far as the sheet shows.
const FAMILIES = ["Academy Engraved LET", "Al Nile", "American Typewriter", "Apple Color Emoji", "Apple SD Gothic Neo", "Apple Symbols", "Arial", "Arial Hebrew", "Arial Rounded MT Bold", "Avenir", "Avenir Next", "Avenir Next Condensed"];
/// Those without Latin letters: iOS writes their names in the system's font, on the line of theirs.
const FOREIGN = { "Al Nile": 2.6, "Apple Color Emoji": 2.4, "Arial Hebrew": 2.4 };
const FIELD = { x: 16, y: 71, height: 44 };
const ROW = 52;

/// A microphone in its measured box: a capsule, the bow under it, and its foot, all lines of one
/// width with round ends.
function microphone({ width, height }) {
  const stroke = 1.5;
  const [middle, half] = [width / 2, stroke / 2];
  const at = (...values) => values.map(round).join(" ");
  const [cup, bow] = [2.45, middle - half];
  const top = 7.1;
  const foot = 4;
  const d = [
    `M${at(middle - cup, half + cup)}a${at(cup, cup)} 0 0 1 ${at(2 * cup, 0)}v${round(6)}a${at(cup, cup)} 0 0 1 ${at(-2 * cup, 0)}Z`,
    `M${at(half, top)}v${round(1.2)}a${at(bow, bow)} 0 0 0 ${at(2 * bow, 0)}v-1.2`,
    `M${at(middle, top + 1.2 + bow)}V${round(height - half)}M${at(middle - foot, height - half)}h${2 * foot}`,
  ].join("");
  return { viewBox: `0 0 ${at(width, height)}`, d, source: "drawn", stroke };
}

function searchField(facts) {
  const [glass, speech] = [facts.probe(ID, "magnifier"), facts.probe(ID, "microphone")];
  return {
    name: "search",
    source: "measured",
    style: {
      position: "relative", height: FIELD.height, marginX: FIELD.x, shrink: 0, alignItems: "center", borderRadius: FIELD.height / 2, color: facts.color("fontMark", ID, "magnifier", "color"),
      background: facts.color("fontField", ID, "field"), boxShadow: `${rim(facts, "fontFieldRim", ID, "field")}, ${floats("10")}`,
    },
    parts: [
      placed(facts, "font-magnifier", glass, magnifier(glass, "drawn"), FIELD),
      { name: "prompt", text: "Search", style: words({ letterSpacing: 0.2, marginStart: 39.6, marginTop: 1, color: facts.color("fontPrompt", ID, "words.search", "color") }) },
      placed(facts, "font-microphone", speech, microphone(speech), FIELD),
    ],
  };
}

/// The fonts that begin with one letter, on a plate with lines between them.
const family = (name, at) => ({
  name: "font",
  source: "measured",
  text: name,
  style: { ...words({ fontFamily: name in FOREIGN ? "system-ui" : `"${name}", system-ui`, lineHeight: "normal" }), paddingTop: 1.6 + (FOREIGN[name] ?? 0), height: ROW + (at ? 1 : 0), shrink: 0, marginX: 16, alignItems: "center", color: "$sheetInk", ...(at ? { borderTop: 1, borderColor: "$fontLine" } : {}) },
});

export function fontSheet(facts) {
  const { height } = facts.frame(ID);
  apart(facts, "fontLine", ID, "line");
  return {
    source: "fontSheet",
    open: [{ what: "The fonts that the user or the application added, and the fonts below the first screen" }],
    root: {
      name: "panel",
      source: "measured",
      style: { ...wide(height, { goesOn: true }), background: facts.color("fontSheet", ID, "sheet") },
      parts: [
        sheetHeader(facts, ID, "font", { text: "Choose Font" }),
        searchField(facts),
        { name: "letter", text: "A", source: "measured", style: { ...words({ fontWeight: 600, color: facts.color("fontLetter", ID, "words.letter", "color") }), marginStart: 36, marginTop: 43.4, marginBottom: 4.93, shrink: 0 } },
        { name: "fonts", source: "measured", style: { direction: "column", marginX: 20, shrink: 0, ...bent(21.3), background: facts.color("fontGroup", ID, "group") }, parts: FAMILIES.map(family) },
      ],
    },
  };
}
