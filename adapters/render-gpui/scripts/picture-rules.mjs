// What a picture may not count as, however few of its pixels differ: a part of it that is wrong as a
// whole, a text with another number of lines, and a variant that the look does not know.
import { SOLID_POINTS } from "./picture-solids.mjs";

/** What dui says when a control has a variant that its look has no word for (`draw.rs`). */
const UNDESCRIBED = /^The look does not describe the variant /;

/** The verdict of a comparison after the rules that only make it worse. `verdict` is what the number
 * of pixels says, `solid` the largest square in points that differs, `heights` the comparison of
 * the texts' heights, and `open` what the look leaves open. A variant that no look describes is
 * drawn like the plain control, so that its picture is right by chance. */
export function strictVerdict(verdict, { solid, heights, open }) {
  if (verdict === "different" || heights.other.length || solid >= SOLID_POINTS) return "different";
  return open.some((what) => UNDESCRIBED.test(what)) ? "limited" : verdict;
}
