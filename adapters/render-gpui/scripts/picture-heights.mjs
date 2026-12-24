// Whether a text has as many lines as the host's. The ink of a text that breaks into another number
// of lines ends lower or higher by about a line, while its color and its first words are right.
//
// The render report has a box for every line that dui paints. The ink of both pictures is looked for
// in the place that the host names and in those lines, so that a line which only one of the two draws
// is seen as well.
import { inkedHeights } from "./picture-texts.mjs";

const middle = ({ y, height }) => y + height / 2;
const isIn = (line, { x, y, width, height }) => {
  const across = line.x + line.width / 2;
  return across >= x - 1 && across <= x + width + 1 && middle(line) >= y - 1 && middle(line) <= y + height + 1;
};

/** The part of a line by which the ink of one picture may be higher than that of the other: a text
 * with one more line has a whole line more. */
const PART = 0.6;

/** Where the ink of a text is looked for: as high as the host's place and the lines together, and as
 * wide as the lines, because the place may be the whole field with the border at its sides. */
function around(frame, lines) {
  const reach = (boxes, side, size) => {
    const from = Math.min(...boxes.map((box) => box[side]));
    return [from, Math.max(...boxes.map((box) => box[side] + box[size])) - from];
  };
  const [[x, width], [y, height]] = [reach(lines, "x", "width"), reach([frame, ...lines], "y", "height")];
  return { x, y, width, height };
}

/** The texts of `places` that are higher or lower than the host's by a line, and those whose height
 * cannot be told, because dui paints no line there or a picture shows no ink. `painted` are the
 * lines of the render report in pixels. */
export function compareHeights(places, painted, pictures) {
  const [other, unchecked] = [[], []];
  for (const { text, frame } of places) {
    const nodes = new Set(painted.filter((line) => isIn(line, frame)).map(({ node }) => node));
    const lines = painted.filter(({ node }) => nodes.has(node));
    const heights = lines.length ? inkedHeights(pictures, around(frame, lines)) : undefined;
    if (!heights) {
      unchecked.push({ text, frame });
      continue;
    }
    // Whatever counts as ink, the one is higher than the other.
    const [[most, fewest], [hostMost, hostFewest]] = heights;
    const apart = Math.max(fewest - hostMost, hostFewest - most);
    if (apart > PART * Math.min(...lines.map(({ height }) => height))) other.push({ text, frame, ours: fewest, host: hostFewest });
  }
  return { other, unchecked };
}
