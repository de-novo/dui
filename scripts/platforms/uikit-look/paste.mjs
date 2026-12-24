// The button that pastes (UIPasteControl). Another process draws it, so its places and colors come
// from the pictures of a simulated iPhone; the shares of its corners are UIKit's answers.
import { round } from "../look-facts.mjs";
import { pasteMark } from "./paste-mark.mjs";

const [WHOLE, ICON, LABEL] = ["paste-button", "paste-button-icon", "paste-button-label"];
/// How round UIKit makes the corners of a button, as a share of its height.
const CORNERS = { "small-corners": 0.125, "medium-corners": 0.175, "large-corners": 0.25, capsule: 0.5 };
/// The words start where the first letter has its own room beside it.
const SIDE = 12;
/// How far before their room the words start: beside the icon, and alone.
const EARLY = { beside: 0.13, alone: 0.47 };
const early = (by) => ({ marginStart: -by, marginEnd: by });

export function pasteButton(facts) {
  const { height, width } = facts.frame(WHOLE);
  const [mark, room] = [facts.probe(WHOLE, "icon"), facts.frame(ICON).width - 2 * SIDE];
  facts.glyph("paste", pasteMark());
  const icon = { width: mark.width, height: mark.height, marginStart: round(mark.x - SIDE), marginEnd: round(room - (mark.x - SIDE) - mark.width) };
  const gap = round(width - facts.frame(LABEL).width - room);
  return {
    source: "paste",
    open: [{ if: ["pressed"], what: "The button while it is touched: another process draws it, and nothing touches the simulated screen" }],
    root: {
      name: "button",
      source: "measured",
      style: { direction: "row", alignItems: "center", justifyContent: "center", gap, height, paddingStart: SIDE, paddingEnd: SIDE, background: "$tint", color: facts.color("pasteInk", WHOLE, "words.label", "color") },
      when: Object.entries(CORNERS).map(([name, share]) => ({ if: [`has:${name}`], style: { borderRadius: round(share * height) } })),
      parts: [
        { name: "icon", only: ["!has:label-only"], glyph: "paste", style: { shrink: 0, ...icon } },
        { name: "label", only: ["!has:icon-only"], text: "Paste", style: { whiteSpace: "nowrap", ...early(EARLY.beside) }, when: [{ if: ["has:label-only"], style: early(EARLY.alone) }] },
      ],
    },
  };
}
