// The gradient that SwiftUI makes of one color (`Color.gradient`). Measured on macOS 26.5 with 240
// colors, and with the same colors in Mac Catalyst: a dark color begins with a lighter one and is
// itself from 70 percent on, a light color is itself up to 30 percent and ends with a darker one.
// The other end is the color mixed with white, or with black, in sRGB and then made 1.2 times as
// colorful around its own luminance. How much white depends on the luminance alone.

const LUMINANCE = [0.2126, 0.7152, 0.0722];
const luminance = (color) => color.reduce((sum, value, at) => sum + value * LUMINANCE[at], 0);
const WHITE = [[0.25, 0.2], [0.5, 0.25], [0.75, 0.3]];
const BLACK = 0.1;
const COLORFUL = 1.2;
const REACH = 0.7;

/** `color` as shares of 255 with the other end of its gradient. */
function otherEnd(color) {
  const white = WHITE.find(([most]) => luminance(color) <= most)?.[1];
  const mixed = color.map((value) => (white === undefined ? value * (1 - BLACK) : value + (1 - value) * white));
  const gray = luminance(mixed);
  return { isLighter: white !== undefined, end: mixed.map((value) => Math.min(Math.max(gray + COLORFUL * (value - gray), 0), 1)) };
}

/** The colors of the gradient from the top down, and where they stand. */
export function gradientOfColor([red, green, blue, alpha]) {
  const own = [red, green, blue, alpha];
  const { isLighter, end } = otherEnd([red, green, blue].map((value) => value / 255));
  const other = [...end.map((value) => Math.round(value * 255)), alpha];
  return isLighter ? { colors: [other, own, own], stops: [0, REACH, 1] } : { colors: [own, own, other], stops: [0, 1 - REACH, 1] };
}
