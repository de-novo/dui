// The weight of a text for a user who asks the system for bold text. Measured with SwiftUI on
// macOS 26.5: each weight is drawn with the glyphs of a heavier one, a regular text two steps
// heavier and a light one a single step.
import { Missing } from "./missing-fact.mjs";

const NAMES = ["ultraLight", "thin", "light", "regular", "medium", "semibold", "bold", "heavy", "black"];
const lastName = (value) => (typeof (value?.api ?? value) === "string" ? (value.api ?? value).split(".").at(-1) : value);

export const appleWeightRules = {
  /** The heavier weight, from the one that the text or a view around it names. */
  bolderText({ rule, read: [fact], near, take, around, like }) {
    const wanted = lastName(fact.value);
    if (wanted === "regular") return {};
    if (wanted !== "bold") throw new Missing(`${fact.path} names no weight of the system`);
    if (near("font(_:)") !== undefined && near("fontWeight(_:)") === undefined) throw new Missing("The weight that the font of the text has by itself is not given");
    const own = near("fontWeight(_:)");
    if (own !== undefined) take("fontWeight(_:)");
    const weight = lastName(own ?? around(rule.weight, "the weight of the text around it") ?? "regular");
    const at = NAMES.indexOf(weight);
    if (at < 0) throw new Missing(`The weight ${weight} is not known`);
    return { gives: [like(rule.weight, NAMES[Math.min(NAMES.length - 1, at < 3 ? at + 1 : at + 2)])] };
  },
};
