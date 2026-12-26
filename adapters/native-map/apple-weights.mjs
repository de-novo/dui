// The weight of a text for a user who asks the system for bold text. Measured with SwiftUI on
// macOS 26.5: each weight is drawn with the glyphs of a heavier one, a regular text two steps
// heavier and a light one a single step.
import { view } from "./appearance.mjs";

const bolder = view("bolderText", 0);
export const appleWeightRules = {
  bolderText(context) {
    const { weight } = context.rule;
    return bolder({ ...context, rule: { weight, gives: weight, font: "font(_:)", own: "fontWeight(_:)" } });
  },
};
