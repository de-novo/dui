// Whether dui writes the host's own words at their places. The pixels do not tell: a calendar
// with another number in every day covers about as much of each place, in the same color.
//
// The host names the text of a place, and the render report has every line that dui paints with
// its box. The lines whose middle lies in the place are what dui writes there. A place without
// a text of the host's is read by the shapes of its glyphs (picture-shifts.mjs).

/** A text without its spaces, since a line that is broken loses the one at its end, and without
 * the marks that show nothing: those for the direction, and the one for a picture in the text. */
const letters = (text) => text.replace(/[\s\p{Cf}\ufffc]+/gu, "");

const isIn = ({ x, y, width, height }, frame) => {
  const [across, down] = [x + width / 2, y + height / 2];
  return across >= frame.x - 1 && across <= frame.x + frame.width + 1 && down >= frame.y - 1 && down <= frame.y + frame.height + 1;
};

/** Whether a text is the wanted one, or the part of it that an ellipsis leaves. */
function says(text, wanted) {
  if (text === wanted) return true;
  const [start, end, more] = text.split("…");
  return end !== undefined && more === undefined && start.length + end.length > 0 && wanted.length > start.length + end.length && wanted.startsWith(start) && wanted.endsWith(end);
}

/** Whether lines that follow each other make the wanted text. Texts that lie over each other,
 * such as the hours of two rings, have their lines in the place of both. */
const isWritten = (lines, says) => lines.some((_, from) => lines.slice(from).some((__, more) => says(lines.slice(from, from + more + 1).map(({ text }) => text).join(""))));

/** Whether one of the lines goes over several places and has the texts of all of them. */
const isShared = (lines, places) =>
  lines.some((line) => {
    const inside = places.filter(({ frame }) => isIn(frame, line)).sort((a, b) => a.frame.x - b.frame.x);
    return inside.length > 1 && line.text === inside.map(({ text }) => letters(text)).join("");
  });

/** Whether a text has the paragraphs of the wanted one in their order with a marker before each, which is
 * no longer than a few letters. */
function hasMarkers(text, paragraphs) {
  let end = 0;
  return paragraphs.every((one) => {
    const start = text.indexOf(one, end);
    const isNear = start > end && start - end <= LONGEST_MARKER;
    end = start + one.length;
    return isNear;
  }) && end === text.length;
}
const LONGEST_MARKER = 6;

/** Whether a text is the wanted one in each way that a model writes a text otherwise than the
 * application gave it, which is what the host records. */
const WAYS = {
  marks: (text, wanted) => [...text].length === [...wanted].length && new Set(text).size === 1,
  uppercase: (text, wanted) => says(text, wanted.toUpperCase()),
  lowercase: (text, wanted) => says(text, wanted.toLowerCase()),
  spaces: (text, wanted) => says(text.replaceAll("\u2423", ""), wanted),
  markers: (text, _wanted, paragraphs) => hasMarkers(text, paragraphs),
};
/** The properties that make a model write its texts in one of these ways. */
const WRITES = { textMask: () => "marks", contentRedaction: () => "marks", invisibleCharacterMarks: () => "spaces", listMarkerFormat: () => "markers", textTransform: (value) => value };

/** How a model writes its texts: with a mark for each letter or space, a marker before each paragraph, or
 * in another case. */
export function waysToWrite(root) {
  const ways = new Set();
  const visit = ({ style = [], children = [] }) => {
    for (const { property, value } of style) {
      const way = Object.hasOwn(WRITES, property) && value.value !== "none" ? WRITES[property](value.value) : "";
      if (Object.hasOwn(WAYS, way)) ways.add(way);
    }
    children.forEach(visit);
  };
  visit(root);
  return [...ways];
}

/** The places at which dui writes another text than the host: `places` have a `text` and a
 * `frame`, and `painted` are the texts of the render report, both in pixels of the picture.
 * `written` are the ways in which the model writes its texts (`waysToWrite`). `unread` are the
 * places where dui paints no line, whose ink alone can be compared. */
export function compareWords(places, painted, written = []) {
  const wrong = [];
  const unread = [];
  const lines = painted.map((line) => ({ ...line, text: letters(line.text) })).filter(({ text }) => text);
  for (const place of places) {
    const { text, frame } = place;
    const wanted = letters(text);
    const paragraphs = text.split("\n").map(letters).filter(Boolean);
    if (!wanted) continue;
    const inside = lines.filter((line) => isIn(line, frame));
    const isRight = (found) => says(found, wanted) || written.some((way) => WAYS[way](found, wanted, paragraphs));
    // A text that is longer than its place goes on outside of it.
    const nodes = new Set(inside.map(({ node }) => node));
    if (!inside.length) unread.push(place);
    else if (!isWritten(inside, isRight) && !isWritten(lines.filter(({ node }) => nodes.has(node)), isRight) && !isShared(inside, places)) wrong.push({ text, ours: inside.map((line) => line.text).join(" "), frame });
  }
  return { wrong, unread };
}
