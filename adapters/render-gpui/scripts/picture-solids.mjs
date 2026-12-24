// Solid parts of a control that are wrong. The number of pixels that differ is measured by the
// whole control, so in a large one a small part, such as an icon that is not drawn, stays below the
// limit of `near`. A square in which every pixel differs shows such a part. It is no edge that stands
// a pixel further: that is a long area, but a thin one.

/** The side in points from which a square that differs is a part of its own. */
export const SOLID_POINTS = 4;

/** The side in pixels of the largest square whose pixels are all set, and where it starts. */
export function largestSquare(mark, width) {
  const sides = new Uint32Array(mark.length);
  let [side, end] = [0, -1];
  for (let at = 0; at < mark.length; at += 1) {
    if (!mark[at]) continue;
    const isInner = at >= width && at % width > 0;
    sides[at] = isInner ? 1 + Math.min(sides[at - 1], sides[at - width], sides[at - width - 1]) : 1;
    if (sides[at] > side) [side, end] = [sides[at], at];
  }
  return side ? { side, x: (end % width) - side + 1, y: Math.floor(end / width) - side + 1 } : { side: 0 };
}

/** The largest square in points that differs, by the marks of a comparison. `isLeftOut` says of a
 * pixel that another rule judges it: that of a text, or one past the end of the window. */
export function solidDifference(mark, width, scale, isLeftOut) {
  const counted = mark.map((set, at) => (set && !isLeftOut(at % width, Math.floor(at / width)) ? 1 : 0));
  return largestSquare(counted, width).side / scale;
}
