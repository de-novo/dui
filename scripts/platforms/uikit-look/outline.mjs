// Rows that hold other rows: the group of SwiftUI that opens under its title, and the rows of a
// list with `children`, each as far in as it lies deep. The arrow at the end of a closed one
// points on, that of an open one down.
import { round } from "../../../target/look-tools/look-facts.cjs";
import { chevron, sideChevron } from "../shapes.mjs";
import { font, label, tinted } from "./shared.mjs";

const [CLOSED, OPEN] = ["list.plain.outline-closed", "list.plain.outline-open"];
const [GROUP, OPEN_GROUP] = ["expander", "expander-expanded"];
const OWN_DRAWING = "The arrow is our own drawing from plain geometry at the measured box and stroke";
const end = ({ x, width }) => x + width;
const middle = ({ y, height }) => y + height / 2;

/// How much further in a row stands than the one that holds it.
export function step(facts) {
  const [outer, inner] = ["line.0", "line.1"].map((name) => facts.probe(OPEN, name));
  return round(inner.x - outer.x);
}

/// The room before a row that others hold, or that the application moves in by `indent` points.
export const indentation = (facts) => ({ name: "indentation", only: ["has:depth|indent"], style: { shrink: 0 }, when: [{ if: ["has:depth", "!has:indent"], style: { width: { times: "depth", dp: step(facts) } } }, { if: ["has:indent"], style: { width: { times: "indent", dp: 1 } } }] });

/// The two arrows. `right` is where the content ends, and `centre` the middle of the row.
function arrows(facts, { closed, opened, glyphs, only = [], right, centre }) {
  const arrow = (name, when, [id, probe], shape, direction) => {
    const mark = facts.probe(id, probe);
    const glyph = `${glyphs}${name[0].toUpperCase()}${name.slice(1)}`;
    facts.glyph(glyph, shape(mark, direction, "drawn"));
    const lower = round(2 * (middle(mark) - centre));
    return {
      name,
      only: [...only, when],
      glyph,
      style: { width: mark.width, height: mark.height, shrink: 0, marginEnd: round(right - end(mark)), ...(lower ? { marginTop: lower } : {}), color: facts.color("outlineArrow", id, probe, "color") },
    };
  };
  return [arrow("closed", "!expanded", closed, sideChevron, "right"), arrow("opened", "expanded", opened, chevron, "down")];
}

/// The arrows at the end of a row of a list. The content ends as far from the side as the line.
export function rowArrows(facts) {
  const [row] = facts.case(CLOSED).parts.places.rows;
  return arrows(facts, { closed: [CLOSED, "arrow.0"], opened: [OPEN, "arrow.0"], glyphs: "outline", only: ["has:children"], right: end(facts.probe(CLOSED, "line.0")), centre: middle(row) });
}

export const openArrows = { if: ["has:children"], what: OWN_DRAWING };

/// A group outside a list: its title in the color of the app, and its content in the middle.
export function expander(facts) {
  const { width, height } = facts.frame(GROUP);
  const words = label(facts, "list-row", "Title");
  const under = facts.frame(OPEN_GROUP).height - height - words.frame.height;
  return {
    source: "outline",
    open: [{ what: OWN_DRAWING }],
    root: {
      name: "group",
      source: "measured",
      style: { direction: "column", width: "fill", ...font(words), color: "$label" },
      parts: [
        {
          name: "header",
          style: { alignItems: "center", height, color: tinted(facts, "outlineTitle", GROUP, "words.title", "color") },
          parts: [{ name: "title", style: { grow: 1, shrink: 1, minWidth: 0, lineHeight: words.frame.height }, slot: "title" }, ...arrows(facts, { closed: [GROUP, "arrow"], opened: [OPEN_GROUP, "arrow"], glyphs: "group", right: width, centre: height / 2 })],
        },
        { name: "body", only: ["expanded"], style: { direction: "column", alignItems: "center", marginTop: round(under), lineHeight: words.frame.height }, slot: "content" },
      ],
    },
  };
}
