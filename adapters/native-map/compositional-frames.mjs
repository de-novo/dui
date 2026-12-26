// The frames that a compositional layout of AppKit or UIKit gives the items, headers and badges of
// a collection view of a known size: sections under each other, groups in a section, items in a
// group. Checked against the frames that NSCollectionView answers for the same layouts (macOS 26.5):
// - The last group of a section keeps the spaces that it has when it is full.
// - A header of a section stands outside its insets, and one that reaches over the start of the
//   section moves the items down.
// - Every frame ends on a pixel, and no badge shows that stands beside the content.
import { call } from "./rust.mts";
import { Missing } from "./missing-fact.mjs";

// An explicitly shared anchor has one offset. Object identity is lost on the wire.
function anchor(key, value) {
  if (key === "itemAnchor" && this.containerAnchor === value) return undefined;
  return value;
}

export function framesOf(layout, counts, view, scale = 2) {
  const result = call({ placement: "frames", value: { layout, counts, view, scale } }, anchor);
  if (result.error) throw new Missing(result.error);
  // Plain items have their source's stacking order, custom items an explicit z.
  for (const section of result.sections) {
    section.items = section.items.map((item) => ({ z: undefined, ...item }));
  }
  return result;
}

export function collectionViews(layout, counts, view, items) {
  const framed = items.some((item) => item.arguments?.frame);
  const matches = Array.isArray(counts) && counts.reduce((total, count) => total + count, 0) === items.length;
  const result = call({ placement: "collectionViews", value: { layout, counts, view, scale: 2, framed, matches } }, anchor);
  if (result?.error) throw new Missing(result.error);
  return result;
}
