// Whether a text has as many lines as the host's. The ink of a text that breaks into another number
// of lines ends lower or higher by about a line, while its color and its first words are right.
//
// The render report has a box for every line that dui paints. The ink of both pictures is looked for
// in the place that the host names and in those lines, so that a line which only one of the two draws
// is seen as well.
import {
  colorsIn,
  furthest,
  inked,
  mostCommon,
  rowsOf,
  spread,
  type Color,
  type Frame,
  type Picture,
} from "./pixels.mts";

export interface Place {
  text: string;
  frame: Frame;
}
/** A line of the render report: the text node it belongs to and its box. */
export interface Line extends Frame {
  node: string;
}
export interface Heights {
  other: (Place & { ours: number; host: number })[];
  unchecked: Place[];
}

const middle = ({ y, height }: Frame) => y + height / 2;
function isIn(line: Frame, { x, y, width, height }: Frame) {
  const across = line.x + line.width / 2;
  return (
    across >= x - 1 &&
    across <= x + width + 1 &&
    middle(line) >= y - 1 &&
    middle(line) <= y + height + 1
  );
}

/** The part of a line from which on the ink of one picture is higher than that of the other: a text
 * with one more line has a whole line more. */
const PART = 0.5;
/** The smallest difference from the ground that counts as ink. */
const FAINTEST = 12;
/** How far from the ground to the host's ink a pixel is that counts at least, and one that counts in
 * any case. A line or an edge that is about half as strong as the text lies between them. */
const [LOOSE, STRICT] = [1 / 3, 2 / 3];

/** Where the ink of a text is looked for: as high as the host's place and the lines together, and as
 * wide as both have in common. The place may be the whole field with the border at its sides, and a
 * line that should have been broken runs out of its box over another ground. */
function around(frame: Frame, lines: Frame[]): Frame {
  const boxes = [frame, ...lines];
  const y = Math.min(...boxes.map((box) => box.y));
  const x = Math.max(frame.x, Math.min(...lines.map((line) => line.x)));
  const right = Math.min(
    frame.x + frame.width,
    Math.max(...lines.map((line) => line.x + line.width)),
  );
  return {
    x,
    y,
    width: right - x,
    height: Math.max(...boxes.map((box) => box.y + box.height)) - y,
  };
}

/** How many rows lie between the first and the last one with this ink. */
function inkHeight(picture: Picture, frame: Frame, ground: Color, ink: Color, part: number) {
  const shown = rowsOf(picture, frame).map((colors) => inked(colors, ground, ink, part) > 0);
  return shown.includes(true) ? shown.lastIndexOf(true) - shown.indexOf(true) + 1 : 0;
}

/** The most and the fewest rows that the ink of a text takes in our picture and in the host's, or
 * nothing where one of them shows none. */
function heightsIn([ours, theirs]: [Picture, Picture], frame: Frame) {
  const [mine, host] = [colorsIn(ours, frame), colorsIn(theirs, frame)];
  if (!mine.length || !host.length) return;
  const [ground, hostGround] = [mostCommon(mine), mostCommon(host)];
  const ink = furthest(host, hostGround);
  if (spread(ink, ground) <= FAINTEST || spread(ink, hostGround) <= FAINTEST) return;
  const own = {
    most: inkHeight(ours, frame, ground, ink, LOOSE),
    fewest: inkHeight(ours, frame, ground, ink, STRICT),
  };
  const other = {
    most: inkHeight(theirs, frame, hostGround, ink, LOOSE),
    fewest: inkHeight(theirs, frame, hostGround, ink, STRICT),
  };
  return own.fewest && other.fewest ? { own, other } : undefined;
}

/** The texts of `places` that are higher or lower than the host's by a line, and those whose height
 * cannot be told, because dui paints no line there or a picture shows no ink. `painted` are the
 * lines of the render report in pixels. */
export function compareHeights(
  places: Place[],
  painted: Line[],
  pictures: [Picture, Picture],
): Heights {
  const found: Heights = { other: [], unchecked: [] };
  for (const { text, frame } of places) {
    const nodes = new Set(painted.filter((line) => isIn(line, frame)).map(({ node }) => node));
    const lines = painted.filter(({ node }) => nodes.has(node));
    const heights = lines.length ? heightsIn(pictures, around(frame, lines)) : undefined;
    if (!heights) {
      found.unchecked.push({ text, frame });
      continue;
    }
    // Whatever counts as ink, the one is higher than the other.
    const { own, other } = heights;
    const apart = Math.max(own.fewest - other.most, other.fewest - own.most);
    if (apart >= PART * Math.min(...lines.map(({ height }) => height)))
      found.other.push({ text, frame, ours: own.fewest, host: other.fewest });
  }
  return found;
}
