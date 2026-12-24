// The button at the end of a field that empties it: a disc with a cross, there while the field
// holds words. Its place, its marks and their colors come from the pictures of an iPhone.
import { round } from "../look-facts.mjs";
import { cross, disc } from "../shapes.mjs";
import { placed } from "./shared.mjs";
import type { Condition, Facts, Part } from "./look-types.mts";

const BORDERED = "text-field.clear";
const BARE = "text-field.borderless.clear-borderless";
const isBare = "variant:borderless";
const NUMBERS = "has:clear-button|clear-button-editing|clear-button-resting";
/// `whileEditing` and `unlessEditing` ask for the field that a person is in, or for any other one.
const SHOWN = [NUMBERS, "slot:text", "!has:clear-button-editing or focused", "!has:clear-button-resting or !focused"];

/// How far the words end before the field does.
function room(facts: Facts, id: string): number {
  const { x, width } = facts.case(id).parts.textRect;
  return round(facts.frame(id).width - x - width);
}
/// How much lower than the middle of the field the disc stands, as a margin above it.
const lower = (facts: Facts, id: string): number => round(2 * facts.probe(id, "clear").y + facts.probe(id, "clear").height - facts.frame(id).height);

/// The room that the words leave to the button.
export const clearRoom = (facts: Facts): Condition[] => [
  { if: [...SHOWN, `!${isBare}`], style: { paddingEnd: room(facts, BORDERED) } },
  { if: [...SHOWN, isBare], style: { paddingEnd: room(facts, BARE) } },
];

/// Without a border the cross has the color of the page, which shows through it.
export function clearButton(facts: Facts): Part {
  const [ground, mark] = ["clear", "cross"].map((name) => facts.probe(BORDERED, name));
  const { width, height } = ground;
  return {
    name: "clear",
    only: SHOWN,
    source: "measured",
    style: { position: "absolute", top: 0, bottom: 0, right: round(facts.frame(BORDERED).width - ground.x - width), alignItems: "center" },
    parts: [
      {
        name: "clear-ground",
        style: { position: "relative", width, height, marginTop: lower(facts, BORDERED) },
        when: [{ if: [isBare], style: { marginTop: lower(facts, BARE) } }],
        parts: [
          { ...placed(facts, "fieldClear", ground, disc(ground, "drawn"), ground), color: facts.color("fieldClear", BORDERED, "clear", "color") },
          { ...placed(facts, "fieldClearCross", mark, cross(mark, "drawn"), ground), color: facts.color("fieldClearCross", BORDERED, "cross", "color") },
        ].map(({ color, style, ...part }) => ({ ...part, style: { ...style, color } })),
      },
    ],
  };
}
