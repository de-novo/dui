// Solid parts of a control that are wrong. The number of pixels that differ is measured by the
// whole control, so in a large one a small part, such as an icon that is not drawn, stays below the
// limit of `near`. A square in which every pixel differs shows such a part. It is no edge that stands
// a pixel further: that is a long area, but a thin one.
import type { Picture } from "./pixels.mts";

/** The side in points from which a square that differs is a part of its own. */
export const SOLID_POINTS = 4;

/** The steps of 255 by which a channel of a fill may be off to one side: from the first number on a
 * fill is counted, from the second on it is a fault. */
const [COUNTED, FAULT] = [6, 9];

/** Says of a pixel that another rule judges it: that of a text, or one past the end of the window. */
export type LeftOut = (x: number, y: number) => boolean;

export interface Square {
  side: number;
  x: number;
  y: number;
}

/** The largest square whose pixels are all set, in pixels. */
export function largestSquare(mark: Uint8Array, width: number): Square | undefined {
  const sides = new Uint32Array(mark.length);
  const side = (at: number) => sides[at] ?? 0;
  let end = -1;
  for (let at = 0; at < mark.length; at += 1) {
    if (!mark[at]) continue;
    const isInner = at >= width && at % width > 0;
    sides[at] = isInner ? 1 + Math.min(side(at - 1), side(at - width), side(at - width - 1)) : 1;
    if (end < 0 || side(at) > side(end)) end = at;
  }
  return end < 0
    ? undefined
    : {
        side: side(end),
        x: (end % width) - side(end) + 1,
        y: Math.floor(end / width) - side(end) + 1,
      };
}

/** The side in points of the largest square that differs, by the marks of a comparison. */
export function solidDifference(
  mark: Uint8Array,
  width: number,
  scale: number,
  isLeftOut: LeftOut,
): number {
  const counted = mark.map((set, at) =>
    set && !isLeftOut(at % width, Math.floor(at / width)) ? 1 : 0,
  );
  return (largestSquare(counted, width)?.side ?? 0) / scale;
}

/** The largest square in which one channel of ours is more than `steps` off to the same side. */
function oneWaySquare(
  ours: Picture,
  theirs: Picture,
  steps: number,
  isLeftOut: LeftOut,
): Square | undefined {
  const { width, height } = ours;
  let best: Square | undefined;
  for (const way of [1, -1])
    for (let channel = 0; channel < 3; channel += 1) {
      const mark = new Uint8Array(width * height);
      let isAny = false;
      for (let at = 0; at < mark.length; at += 1) {
        const off =
          way *
          ((ours.pixels[at * ours.channels + channel] ?? 0) -
            (theirs.pixels[at * theirs.channels + channel] ?? 0));
        if (off <= steps || isLeftOut(at % width, Math.floor(at / width))) continue;
        mark[at] = 1;
        isAny = true;
      }
      const square = isAny ? largestSquare(mark, width) : undefined;
      if (square && square.side > (best?.side ?? 0)) best = square;
    }
  return best;
}

/** A fill that is off by less than the limit of the comparison, in points. */
export interface FaintFill extends Square {
  /** The fewest steps by which all of it is off. */
  over: number;
  isFault: boolean;
}

/** The largest square of at least 4 x 4 points whose color is off to one side, by more than a fault
 * where there is one. */
export function faintFill(
  ours: Picture,
  theirs: Picture,
  scale: number,
  isLeftOut: LeftOut,
): FaintFill | undefined {
  const large = (over: number): FaintFill | undefined => {
    const square = oneWaySquare(ours, theirs, over, isLeftOut);
    if (!square || square.side < SOLID_POINTS * scale) return undefined;
    return {
      side: square.side / scale,
      x: square.x / scale,
      y: square.y / scale,
      over,
      isFault: over === FAULT,
    };
  };
  const counted = large(COUNTED);
  return counted && (large(FAULT) ?? counted);
}
