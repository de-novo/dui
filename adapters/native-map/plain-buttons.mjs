// What a button without a configuration (`UIButton(type:)`) shows beside its title and its picture:
// the shadow of the title, and where the insets of the application move the two.
import { tintColor } from "./row-labels.mjs";

const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const SIDES = ["top", "left", "bottom", "right"];
const onlyNames = (value, names) => !!value && typeof value === "object" && Object.keys(value).every((name) => names.includes(name));

export const plainButtonActions = {
  // `insets` names the part: `insets title` gives `title-top`, `title-left` and so on.
  insets(found, value, { rule }) {
    const sides = isNode(value) ? value.arguments : value;
    if (!onlyNames(sides, SIDES) || !Object.values(sides).every(Number.isFinite)) return false;
    for (const [side, room] of Object.entries(sides)) if (room) found.numbers[`${rule.insets}-${side}`] = room;
  },
  // The shadow is the title once more, in a color of its own.
  titleShadow(found, value, { rule, given }) {
    if (value === null) return;
    const color = tintColor(value);
    if (!color) return false;
    const title = given[rule.titleShadow];
    if (typeof title !== "string") return title === undefined ? undefined : false;
    found.slots.shadow = [{ type: "shadow", declares: [["color", color]], children: [title] }];
  },
  // The label of the button, of which UIKit leaves the place of the shadow to the application.
  shadowOffset(found, label) {
    const offset = label?.arguments?.shadowOffset;
    if (!isNode(label) || !onlyNames(label.arguments ?? {}, ["shadowOffset"])) return false;
    if (offset === undefined) return;
    if (!onlyNames(offset, ["width", "height"])) return false;
    const { width = 0, height = 0 } = offset;
    if (![width, height].every(Number.isFinite)) return false;
    Object.assign(found.numbers, { "shadow-x": width, "shadow-y": height });
  },
};
