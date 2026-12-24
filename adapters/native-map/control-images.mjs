// Images of an application in place of the parts of a control of UIKit, by the size that the part
// gives them (rules/input/content/apple-control-images.v1.json).
import { ownPicture, stretchedPicture } from "./bar-appearance.mjs";

/** A picture that fills its place as CSS `object-fit` says. */
export const fitted = (item, fit) => ({ ...item, declares: [["width", "100%"], ["height", "100%"], ["replacedContentFit", fit]] });

/** The size of a picture: that of the part, as wide as the part with its own height, or its own.
 * `undefined` when the image does not say a height that it needs. */
export const SIZED = { fills: (item) => fitted(item, "fill"), across: (item) => stretchedPicture(item), own: ownPicture };

export const controlImageActions = {
  // A picture behind each segment that is in this state.
  behindEach(found, value, { rule }) {
    if (value === null) return;
    (found.behindEach ??= {})[rule.behindEach] = SIZED.fills(value);
    found.numbers["own-grounds"] = 1;
  },
  // A picture that UIKit does not draw, for which it leaves room.
  roomFor(found, value, { rule }) {
    if (value === null) return;
    const width = value.arguments?.size?.width;
    if (!Number.isFinite(width)) return false;
    found.numbers[rule.roomFor] = width;
  },
};

/** The segments with the picture that stands behind each: that of its state, or the one for all. */
export function withGrounds(segments, behind) {
  if (!behind) return segments;
  return segments.map((segment) => {
    const { state = [] } = segment.control ?? {};
    const ground = (state.includes("selected") && behind.selected) || behind.normal;
    return ground && segment.control ? { ...segment, slots: { ...segment.slots, "background-image": [ground] } } : segment;
  });
}
