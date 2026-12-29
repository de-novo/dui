// The marks of the panel of files, drawn from plain circles and boxes at the places that the
// pictures give. No symbol of the system is copied.
import { round } from "../../../target/look-tools/look-facts.cjs";

const at = (...values) => values.map(round).join(" ");
const shape = (width, height, d) => ({ viewBox: `0 0 ${at(width, height)}`, d, source: "drawn" });
const circle = (x, y, radius, way = 1) => `M${at(x - radius, y)}a${at(radius, radius)} 0 1 ${way} ${at(2 * radius, 0)}a${at(radius, radius)} 0 1 ${way} ${at(-2 * radius, 0)}Z`;

/// A full circle with the two hands of a clock cut out: up to the hour and to the left.
export function clock({ width }) {
  const [middle, thin] = [width / 2, width * 0.035];
  const [low, high, left] = [middle + width * 0.055, width * 0.155, width * 0.2];
  const arc = (x, y) => `a${at(thin, thin)} 0 0 0 ${at(x, y)}`;
  const hands = `M${at(middle + thin, low - thin)}V${at(high + thin)}${arc(-2 * thin, 0)}V${at(low - 2 * thin)}H${at(left + thin)}${arc(0, 2 * thin)}H${at(middle)}${arc(thin, -thin)}Z`;
  return shape(width, width, circle(middle, middle, middle) + hands);
}

/// A full folder with a tab, and a bright line where its front begins. `right` is its side, less
/// than the box where something else stands beside it.
function outline(right, top, bottom) {
  const bend = 2.9;
  const corner = (x, y) => `a${at(bend, bend)} 0 0 1 ${at(x, y)}`;
  const [slit, end] = [top + 4.5, right - 2];
  const body = `M${at(0, top + bend)}${corner(bend, -bend)}H6.6Q8 ${at(top)} 8.9 ${at(top + 1)}Q10 ${at(top + 2.2)} 11.6 ${at(top + 2.2)}H${at(right - bend)}${corner(bend, bend)}V${at(bottom - bend)}${corner(-bend, bend)}H${at(bend)}${corner(-bend, -bend)}Z`;
  return `${body}M2 ${at(slit + 2)}H${at(end)}V${at(slit + 1.4)}q0 -1.4 -1.4 -1.4H3.4q-1.4 0 -1.4 1.4Z`;
}
export const folder = ({ width, height }) => shape(width, height, outline(width, 0, height));

/// The same folder under a round picture of a person, with a gap around the circle.
export function sharedFolder({ width, height }) {
  const [radius, gap] = [5.75, 1.4];
  const [x, y] = [width - radius, radius];
  const [right, top, bottom, bend] = [25.8, 0.4, height, 2.9];
  const far = radius + gap;
  const across = (level) => x - Math.sqrt(far ** 2 - (level - y) ** 2);
  const [upper, slit] = [top + 2.2, top + 4.5];
  const low = y + Math.sqrt(far ** 2 - (right - x) ** 2);
  const corner = (dx, dy) => `a${at(bend, bend)} 0 0 1 ${at(dx, dy)}`;
  const past = (to, level) => `A${at(far, far)} 0 0 0 ${at(to, level)}`;
  const body = `M${at(0, top + bend)}${corner(bend, -bend)}H6.6Q8 ${at(top)} 8.9 ${at(top + 1)}Q10 ${at(upper)} 11.6 ${at(upper)}H${at(across(upper))}${past(across(slit), slit)}H3.4q-1.4 0 -1.4 1.4V${at(slit + 2)}H${at(across(slit + 2))}${past(right, low)}V${at(bottom - bend)}${corner(-bend, bend)}H${at(bend)}${corner(-bend, -bend)}Z`;
  const head = `M${at(x - 1.9, y - 1.6)}a1.9 2.1 0 1 0 3.8 0a1.9 2.1 0 1 0 -3.8 0Z`;
  const chest = `M${at(x - 3.4, y + 2.8)}a3.4 1.7 0 1 0 6.8 0a3.4 1.7 0 1 0 -6.8 0Z`;
  return shape(width, height, body + circle(x, y, radius) + head + chest);
}
