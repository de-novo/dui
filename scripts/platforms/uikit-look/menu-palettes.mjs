// What stands side by side in a menu of iOS 26: actions of a small or a medium size, and a palette of
// pictures of which one may be chosen. From the pictures of a simulated iPhone.
import { round } from "../../../target/look-tools/look-facts.cjs";
import { apart } from "./shared.mjs";

const [PALETTE, MEDIUM] = ["menu-palette", "menu-medium"];
/// The room of a row at both sides, by what it holds.
const SIDES = { actions: 8, palette: 18 };
/// How high a row of small and one of medium actions is, and the middle of a picture in either.
const SMALL = { height: 31.67, middle: 16 };
const LARGER = { height: 57, middle: 18 };
/// The words under the picture of a medium action, from the top of the row.
const NAMES = { size: 12, line: 16, top: 34 };
/// A palette rises over the row it stands in; the next row follows without a line.
const RAISED = { by: 2, height: 54 };

export function menuPalette(facts) {
  const { width } = facts.frame(PALETTE);
  const row = (sides, height) => ({ width: width - 2 * sides, height, marginStart: sides, marginEnd: sides });
  return {
    source: "menu",
    hands: ["number:small", "number:medium"],
    open: [{ if: ["!has:small|medium"], what: "A palette with more pictures than its row has room for, which a finger moves along" }],
    root: {
      name: "row",
      source: "measured",
      style: { ...row(SIDES.palette, RAISED.height), alignItems: "start" },
      when: [
        { if: ["has:small"], style: row(SIDES.actions, SMALL.height) },
        { if: ["has:medium"], style: row(SIDES.actions, LARGER.height) },
      ],
      parts: [{ name: "place", style: { grow: 1, flexBasis: 0, minWidth: 0, justifyContent: "center" }, repeat: "slot:content", slot: "item" }],
    },
  };
}

export function menuSwatch(facts) {
  // The probe reaches from the left edge of the chosen place to the picture in it.
  const { height: side } = facts.probe(PALETTE, "swatch");
  const middle = (at) => ({ position: "relative", top: at, width: 0, height: 0, alignItems: "center", justifyContent: "center" });
  const inMiddle = round(side / 2 - RAISED.by);
  return {
    source: "menu",
    open: [{ if: ["pressed"], what: "A picture while it is touched: nothing touches the simulated screen" }],
    root: {
      name: "swatch",
      source: "measured",
      style: { position: "relative", direction: "column", alignItems: "center", width: "100%" },
      when: [
        { if: ["variant:destructive"], style: { color: "$menuDestructive" } },
        { if: ["disabled"], style: { color: "$menuOff" } },
      ],
      parts: [
        {
          name: "chosen",
          only: ["checked", "!has:small|medium"],
          style: { position: "absolute", left: "50%", top: -RAISED.by, marginStart: -side / 2, square: side, borderRadius: 8.3, background: apart(facts, "menuChosen", PALETTE, "swatch", "color") },
        },
        { name: "icon", only: ["slot:icon"], style: middle(inMiddle), when: [{ if: ["has:small"], style: { top: SMALL.middle } }, { if: ["has:medium"], style: { top: LARGER.middle } }], slot: "icon" },
        {
          name: "label",
          only: ["has:medium"],
          style: { position: "absolute", left: 0, right: 0, top: NAMES.top, justifyContent: "center", fontSize: NAMES.size, lineHeight: NAMES.line, fontWeight: 500, whiteSpace: "nowrap", color: apart(facts, "menuName", MEDIUM, "words.name", "color") },
          slot: "label",
        },
      ],
    },
  };
}
