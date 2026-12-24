// The round button after the field of a search bar that ends the search: glass like that of the
// field, with a cross. An iPhone has it; Mac Catalyst leaves it out. The runtime of an iPhone gives
// its place and its cross, and the field its glass.
import { round } from "../look-facts.mjs";
import { cross } from "../shapes.mjs";
import { placed } from "./shared.mjs";
import type { Box, Condition, Facts, Mark, Open, Part, Style } from "./look-types.mts";

const CASE = "search-field.bar.cancel";
const SHOWN = ["variant:bar", "has:cancel"];

/// The cross and the room that the button takes from the field, where the host draws them.
function button(facts: Facts, field: Box) {
  const { height, width } = facts.case(CASE).parts.fieldFrame;
  const mark: Mark | undefined = facts.case(CASE).scenes.light.measured.cross;
  if (mark === undefined) return;
  // The button is as wide as the field is high, and ends as far from the side as the field begins.
  const middle = mark.x + mark.width / 2;
  const start: number = round(Math.round(middle - height / 2) - field.x - width);
  return { mark, space: start, taken: round(field.height + start) as number };
}

/// The field ends before the button.
export function cancelRoom(facts: Facts, field: Box): Condition[] {
  const found = button(facts, field);
  return found ? [{ if: SHOWN, style: { width: { percent: 100, plus: -2 * field.x - found.taken } } }] : [];
}

/// A part that is as wide as the bar, which reaches past the button.
export function pastCancel(facts: Facts, field: Box, part: Part & { style: { right: number } }): Part {
  const found = button(facts, field);
  return found ? { ...part, when: [...(part.when ?? []), { if: SHOWN, style: { right: round(part.style.right - found.taken) } }] } : part;
}

export function cancelButton(facts: Facts, field: Box, edge: Style): Part[] {
  const found = button(facts, field);
  if (!found) return [];
  const { mark, taken } = found;
  const box = { x: mark.x + mark.width / 2 - field.height / 2, y: mark.y + mark.height / 2 - field.height / 2 };
  const glyph = placed(facts, "searchCancel", mark, cross(mark, "drawn"), box);
  return [
    {
      name: "cancel",
      only: SHOWN,
      source: "measured",
      style: { position: "absolute", top: 0, right: -taken, width: field.height, height: field.height, borderRadius: field.height / 2, ...edge, background: "$searchFill" },
      // Until a person searches, the button is off.
      parts: [{ ...glyph, style: { ...glyph.style, color: "$tertiaryLabel" }, when: [{ if: ["focused"], style: { color: "$label" } }] }],
    },
  ];
}

export const CANCEL_OPEN: Open[] = [{ if: ["has:cancel", "focused"], what: "The color of the cross while a person searches; the first color of labels is drawn" }];
