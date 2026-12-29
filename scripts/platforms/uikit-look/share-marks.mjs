// The marks of the sheet that shares things, drawn from plain lines, circles and boxes at the
// places that the pictures give. No symbol of the system is copied.
import { round } from "../../../target/look-tools/look-facts.cjs";

const at = (...values) => values.map(round).join(" ");
const shape = (width, height, d, stroke) => ({ viewBox: `0 0 ${at(width, height)}`, d, source: "drawn", ...(stroke ? { stroke } : {}) });

/// A capital A beside a text cursor.
export const letterA = ({ width, height }) => shape(width, height, "M1.2 23.2L8.2 5.4L15.3 23.2M3.6 17.6H12.9", 2.4);
export const cursor = ({ width, height }) => shape(width, height, `M22.4 .9V${at(height - 0.9)}M18.4 .9H26.4M18.4 ${at(height - 0.9)}H26.4`, 1.8);

const circle = (x, y, radius, way) => `M${at(x - radius, y)}a${at(radius, radius)} 0 1 ${way} ${at(2 * radius, 0)}a${at(radius, radius)} 0 1 ${way} ${at(-2 * radius, 0)}Z`;
/// A compass: a ring and a needle with a hole in its middle.
export function compass({ width }) {
  const middle = width / 2;
  const needle = "M20.9 6.4L17 15.8L7.1 21.5L11 11.5Z";
  return shape(width, width, circle(middle, middle, middle, 1) + circle(middle, middle, middle - 2.3, 0) + needle + circle(middle, middle, 1.7, 0));
}

/// A page from its corner, with its upper right one folded over. `from` and `to` name where its
/// outline begins and ends when another page lies over it.
function page(x, y, { from, to } = {}) {
  const [width, height, fold, bend] = [18.4, 24.3, 9.8, 2];
  const [right, bottom] = [x + width, y + height];
  const start = from === undefined ? `M${at(x, y + bend)}` : `M${at(x, from)}V${at(y + bend)}`;
  const outline = `${start}a${at(bend, bend)} 0 0 1 ${at(bend, -bend)}H${at(right - fold)}L${at(right, y + fold)}V${at(bottom - bend)}a${at(bend, bend)} 0 0 1 ${at(-bend, bend)}`;
  const rest = to === undefined ? `H${at(x + bend)}a${at(bend, bend)} 0 0 1 ${at(-bend, -bend)}Z` : `H${at(to)}`;
  return `${outline}${rest}M${at(right - fold, y)}V${at(y + fold - 1)}a1 1 0 0 0 1 1H${at(right)}`;
}
export const pages = ({ width, height }) => shape(width, height, page(7.5, 1.05, { from: 6.5, to: 20.4 }) + page(1.05, 7.6), 2.1);

export function folder({ width, height }) {
  const [left, top, right, bottom, bend] = [1.05, 1.05, width - 1.05, height - 1.05, 2.4];
  const arc = (x, y) => `a${at(bend, bend)} 0 0 1 ${at(x, y)}`;
  return shape(width, height, `M${at(left, top + bend)}${arc(bend, -bend)}H8.8L12.6 3.5H${at(right - bend)}${arc(bend, bend)}V${at(bottom - bend)}${arc(-bend, bend)}H${at(left + bend)}${arc(-bend, -bend)}ZM4.3 7.6H28.4`, 2.1);
}

export function glasses({ width, height }) {
  const [middle, radius] = [height / 2, height / 2 - 1.2];
  const lens = height / 2 + 2.75;
  return shape(width, height, `${circle(lens, middle, radius, 1)}${circle(width - lens, middle, radius, 1)}M1.2 ${at(middle)}H${at(lens - radius)}M${at(width - 1.2, middle)}H${at(width - lens + radius)}M${at(lens + radius, middle - 0.6)}q${at((width - 2 * lens - 2 * radius) / 2, -1.6, width - 2 * lens - 2 * radius, 0)}`, 2.4);
}
