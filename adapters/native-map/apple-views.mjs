// Facts of a view that change what its other facts draw: the tint while the view is dimmed,
// the margins of the view above it, bounds that are turned and the edges of the safe area.
// Measured on Mac Catalyst and macOS 26.5.
import { Missing } from "./missing-fact.mjs";
import { view } from "./appearance.mjs";

const lengthOf = (value) => value?.value ?? value;
export const appleViewRules = {
  dimmedTint: view("dimmedTint"),
  keptMargins: view("keptMargins"),
  turnedContent: view("turnedContent"),

  /** `edgesIgnoringSafeArea` leaves out the safe area of the screen. What it does with the
   * keyboard could not be measured. */
  screenEdges({ rule, read, around, like }) {
    const keyboard = lengthOf(around.ifGiven(rule.keyboard)?.height ?? 0);
    if (keyboard > 0) throw new Missing("What the modifier does with the room of the keyboard is not known");
    return { gives: [like(rule.gives, { regions: { value: "container" }, edges: { value: read.at(-1).value } })] };
  },

  /** A hidden view leaves its stack, unless the stack keeps the room of hidden views. */
  hiddenInStack({ rule, read, around, like }) {
    if (read.at(-1).value !== true || around.ifGiven(rule.leaves) !== false) return { gives: read };
    return { gives: [like("model", undefined, { model: { property: "visibility", value: { kind: "keyword", value: "hidden" } } })] };
  },
};
