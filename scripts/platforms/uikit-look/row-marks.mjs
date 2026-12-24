// What a cell of UIKit shows beside its content while the user edits the list: the circle that says
// whether the row is one of the chosen, and the handle that moves it. Each is a control of its own in a
// slot of the row, as an accessory is in its cell.
import { round } from "../look-facts.mjs";
import { check, disc, ring as circle } from "../shapes.mjs";
import { rooms } from "./row-accessories.mts";
import { label, tinted } from "./shared.mjs";

const [OFF, ON, MOVED] = ["list-row.choose", "list-row.choose-on-selected", "list-row.reorder"];
/// A table (UITableView) puts its marks further from the sides than the cell of a list does.
const [TABLE_OFF, TABLE_MOVED] = ["list.plain.choose", "list.plain.reorder"];

/// The margin above a mark that stands off the middle of its row.
const aside = (facts, id, mark) => round(2 * (mark.y + mark.height / 2) - facts.frame(id).height);
/// The room of a mark: the usual one, one as wide as its picture, or the one that the application says.
const widths = (facts, id) => [
  { if: ["has:own-width"], style: { width: facts.case(id).parts.pictures[0].width } },
  { if: ["has:reserved"], style: { width: { times: "reserved", dp: 1 } } },
];
const middleOf = ({ x, width }) => x + width / 2;

/// The circle in its room in front of the content. In a table the room begins where the text of a row
/// begins, and in a cell further out.
export function rowCheck(facts) {
  const [ring, full, sign] = [facts.probe(OFF, "choose"), facts.probe(ON, "choose"), facts.probe(ON, "check")];
  const { width, height } = ring;
  const { usual, start } = rooms(facts);
  const text = label(facts, "list-row", "Title").frame.x;
  facts.glyph("rowCheckRing", circle(ring, "drawn"));
  facts.glyph("rowCheckDisc", disc(full, "drawn"));
  facts.glyph("rowCheckSign", check(sign, "drawn"));
  const inTable = round(facts.probe(TABLE_OFF, "disc").x - ring.x);
  const over = (one) => ({ position: "absolute", left: round(one.x - ring.x), top: round(one.y - ring.y), width: one.width, height: one.height });
  return {
    source: "listCell",
    root: {
      name: "check",
      source: "measured",
      style: { shrink: 0, alignItems: "center", justifyContent: "center", width: usual, marginTop: aside(facts, OFF, ring), marginStart: round(start - text) },
      when: [{ if: ["variant:table"], style: { marginStart: round(start - text + inTable) } }, ...widths(facts, OFF)],
      parts: [
        {
          name: "circle",
          style: { position: "relative", shrink: 0, width, height },
          parts: [
            { name: "ring", only: ["!selected"], glyph: "rowCheckRing", style: { ...over(ring), color: facts.color("rowCheckRing", OFF, "choose", "color") } },
            { name: "disc", only: ["selected"], glyph: "rowCheckDisc", style: { ...over(full), color: tinted(facts, "rowCheckFill", ON, "choose", "color") } },
            { name: "sign", only: ["selected"], glyph: "rowCheckSign", style: { ...over(sign), color: facts.color("rowCheckMark", ON, "check", "color") } },
          ],
        },
      ],
    },
  };
}

/// The three lines at the end of a row that can be moved, in the room at its end.
export function rowHandle(facts) {
  const mark = facts.probe(MOVED, "handle");
  const { usual, end } = rooms(facts);
  const line = round(mark.area / (3 * mark.width));
  const inTable = round(middleOf(mark) - middleOf(facts.probe(TABLE_MOVED, "handle")));
  return {
    source: "listCell",
    root: {
      name: "handle",
      source: "measured",
      style: { shrink: 0, alignItems: "center", justifyContent: "center", width: usual, marginStart: end, marginTop: aside(facts, MOVED, mark) },
      when: [{ if: ["variant:table"], style: { marginEnd: inTable } }, ...widths(facts, MOVED)],
      parts: [
        {
          name: "lines",
          style: { direction: "column", justifyContent: "spaceBetween", shrink: 0, width: mark.width, height: mark.height },
          parts: [0, 1, 2].map((at) => ({ name: `line-${at}`, style: { height: line, borderRadius: line / 2, background: facts.color("rowHandle", MOVED, "handle", "color") } })),
        },
      ],
    },
  };
}
