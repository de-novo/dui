// The marks of the sheet of text formats, drawn from plain lines in the boxes that its pictures
// show: letters with their strokes, lines of text, a pencil. No symbol of the system is copied.
import { round } from "../../../target/look-tools/look-facts.cjs";

const at = (...values) => values.map(round).join(" ");
/// A shape in the box of a mark, stroked with round caps or filled.
const shape = ({ width, height }, d, stroke) => ({ viewBox: `0 0 ${at(width, height)}`, d, source: "drawn", ...(stroke ? { stroke: round(stroke) } : {}) });
/// Lines with round caps, evenly from the top of a box to its bottom. Each has its width and
/// stands at `side` of the room that it leaves: 0 at the start, 1 at the end. A mark counts a pixel
/// that a line covers in part, so a line is a little shorter than its mark.
const PART = 0.4;
export function lines(mark, marked, side = 0) {
  const widths = marked.map((width) => width - PART);
  const inked = (stroke) => widths.reduce((sum, width) => sum + width, 0) - widths.length * stroke * (1 - Math.PI / 4);
  let stroke = 1;
  for (let step = 0; step < 16; step += 1) stroke = mark.area / inked(stroke);
  const gap = (mark.height - stroke) / Math.max(widths.length - 1, 1);
  const d = widths.map((width, row) => {
    const start = PART / 2 + (mark.width - PART - width) * side + stroke / 2;
    return `M${at(start, stroke / 2 + row * gap)}h${round(Math.max(width - stroke, 0.01))}`;
  });
  return shape(mark, d.join(""), stroke);
}

/// The three marks of a list, discs or dashes that are `long` times as wide as high.
export function listMarks(mark, long) {
  const high = Math.sqrt(mark.area / 3 / (long - 1 + Math.PI / 4));
  const start = (mark.width - long * high) / 2 + high / 2;
  const rows = [0, 1, 2].map((row) => high / 2 + (row * (mark.height - high)) / 2);
  return shape(mark, rows.map((y) => `M${at(start, y)}h${round(Math.max((long - 1) * high, 0.01))}`).join(""), high);
}

/// The slanted capital with its serifs.
export function italic(mark, stroke = 1.6) {
  const [serif, half] = [7.4, stroke / 2];
  const foot = mark.height - half;
  return shape(mark, `M${at(mark.width - serif + half, half)}h${round(serif - stroke)}M${at(half, foot)}h${round(serif - stroke)}M${at(mark.width - serif / 2 - 0.2, half)}L${at(serif / 2 + 0.2, foot)}`, stroke);
}

/// The capital over a line of its own.
export function underlined(mark, stroke = 1.7) {
  const [half, foot, line] = [stroke / 2, 14, 1.3];
  const radius = (mark.width - stroke) / 2;
  const letter = `M${at(half, half)}V${round(foot - half - radius)}A${at(radius, radius)} 0 0 0 ${at(mark.width - half, foot - half - radius)}V${round(half)}`;
  return [shape(mark, letter, stroke), shape(mark, `M${at(line / 2, mark.height - line / 2)}H${round(mark.width - line / 2)}`, line)];
}

/// The capital that a thin line strikes out.
export function struck(mark, stroke = 1.7) {
  const letter = "M12 3.6C11.6 1.9 10 .85 7.9 .85C5.4 .85 3.6 2.1 3.6 4C3.6 5.6 4.7 6.3 6.6 6.8L9.6 7.5C11.6 8 12.5 9 12.5 10.5C12.5 12.3 10.6 13.5 8 13.5C5.6 13.5 3.8 12.3 3.4 10.5";
  return [shape(mark, letter, stroke), shape(mark, `M.5 ${round(mark.height / 2)}H${round(mark.width - 0.5)}`, 1)];
}

/// A pencil that leans to the right: its body with rounded ends, two bands and the lead.
export function pencil(mark) {
  const body = "M3.6 10.4L12.1 1.8Q13.2 .8 14.3 1.8L16.2 3.6Q17.2 4.6 16.2 5.6L7.5 14Q5.3 15.1 2.8 15.2Q2.4 12.4 3.6 10.4Z";
  return shape(mark, `${body}M11.5 2.6L14.9 5.9M3.3 10.4L7.2 13.9M2.2 15.2L.9 15.7`, 1.3);
}

/// A triangle that points `left` or `right`, with round corners.
export function pointer(mark, direction) {
  const [stroke, { width, height }] = [1.6, mark];
  const [tip, base] = direction === "left" ? [stroke * 0.6, width - stroke / 2] : [width - stroke * 0.6, stroke / 2];
  const edge = `M${at(tip, height / 2)}L${at(base, stroke * 0.6)}V${round(height - stroke * 0.6)}Z`;
  return [shape(mark, edge), shape(mark, edge, stroke)];
}

/// A line that ends in an arrow above and below.
export function upDown(mark) {
  const [middle, wing, foot] = [mark.width / 2, 3.9, mark.height - 3.9];
  return shape(mark, `M${at(middle, 0)}L${at(mark.width, wing)}H${round(middle + 0.6)}V${round(foot)}H${round(mark.width)}L${at(middle, mark.height)}L${at(0, foot)}H${round(middle - 0.6)}V${wing}H0Z`);
}
