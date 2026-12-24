// The pictures that an application puts in place of a part of a control (apple-part-images.v1.json).

const isLength = (value) => Number.isFinite(value) && value >= 0;

const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";

export const partImageActions = {
  // A picture that UIKit makes as wide as its place, at its own height.
  across(found, picture, { rule }) {
    if (picture === null) return;
    if (!isNode(picture)) return false;
    found.slots[rule.across] = [{ ...picture, declares: [["width", "100%"], ["replacedContentFit", "fill"]] }];
  },
  // The pictures of several states, each `{ at, value }`, in the slot of its state. One that UIKit
  // makes as wide as its place keeps its height.
  byState(found, pictures, { rule }) {
    for (const { at, value } of pictures) {
      const name = typeof at === "string" ? at.split(".").at(-1) : at;
      if (!Object.hasOwn(rule.byState, name)) return false;
      if (partImageActions.across(found, value, { rule: { across: rule.byState[name] } }) === false) return false;
    }
  },
  // A picture of which only the room is left: its width is a number of the control. A picture that
  // does not say its size leaves the argument open.
  pictureWidth(found, picture, { rule }) {
    if (picture === null) return;
    const width = picture?.arguments?.size?.width;
    if (!isLength(width)) return false;
    found.numbers[rule.pictureWidth] = width;
  },
};
