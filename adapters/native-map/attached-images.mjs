// The place of an image in a line of AppKit text (`NSTextAttachment`). Measured on macOS 26.5 by
// drawing a string: the image is as large as its bounds and stands that far over the baseline, and
// their `x` changes nothing. The padding takes room from the image at both sides, not from the text.
import { Missing } from "./missing-fact.mjs";

const points = (value) => ({ kind: "length", value, unit: "px" });

export const attachedImageActions = {
  /** The bounds as `[x, y, width, height]`. Empty ones leave the image at its own size. */
  attachedAt(found, bounds) {
    const [, up, width, height] = Array.isArray(bounds) ? bounds : [bounds?.x, bounds?.y, bounds?.width, bounds?.height];
    if (![up, width, height].every(Number.isFinite)) return false;
    if (width && height) found.style.push(["width", width], ["height", height]);
    if (up) found.style.push(["verticalAlign", points(up)]);
  },

  /** The room at both sides of the image, which is inside its own width. */
  insetBeside(found, padding, { rule, given }) {
    if (!Number.isFinite(padding)) return false;
    if (!padding) return;
    if (!given[rule.insetBeside]) throw new Missing("The size of the image, of which the padding takes a part");
    found.style.push(["boxSizing", "border-box"], ["paddingStart", padding], ["paddingEnd", padding]);
  },
};
