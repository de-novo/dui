// What a cell of UIKit shows beside its content while the user edits the list: the circle that says
// whether the row is one of the chosen, and the handle that moves it. Each is a control of its own in a
// slot of the row, as an accessory is in its cell.
import { round } from "../../../target/look-tools/look-facts.cjs";
import { check, disc, ring as circle } from "../shapes.mjs";
import { label, tinted } from "./shared.mjs";

const [OFF, ON, MOVED] = ["list-row.choose", "list-row.choose-on-selected", "list-row.reorder"];
/// A table (UITableView) puts its marks further from the sides than the cell of a list does.
const [TABLE_OFF, TABLE_MOVED] = ["list.plain.choose", "list.plain.reorder"];

/// The margin above a mark that stands off the middle of its row.
const aside = (facts, id, mark) => round(2 * (mark.y + mark.height / 2) - facts.frame(id).height);

/// The place in front of a row's content, up to where the content begins without a picture. A picture
/// stands as far before the title as the row says, and so does the circle.
export function rowCheck(facts) {
  const [ring, full, sign] = [facts.probe(OFF, "choose"), facts.probe(ON, "choose"), facts.probe(ON, "check")];
  const { width, height } = ring;
  const { imageToText } = facts.case("list-row.image").parts;
  const start = label(facts, "list-row", "Title").frame.x;
  const before = ring.x;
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
      style: { position: "relative", shrink: 0, width, height, marginTop: aside(facts, OFF, ring), marginStart: round(before - start), marginEnd: round(label(facts, OFF, "Title").frame.x - before - width - imageToText) },
      when: [{ if: ["variant:table"], style: { marginStart: round(before - start + inTable) } }],
      parts: [
        { name: "ring", only: ["!selected"], glyph: "rowCheckRing", style: { ...over(ring), color: facts.color("rowCheckRing", OFF, "choose", "color") } },
        {
          name: "disc",
          only: ["selected"],
          glyph: "rowCheckDisc",
          style: { ...over(full), color: tinted(facts, "rowCheckFill", ON, "choose", "color") },
        },
        {
          name: "sign",
          only: ["selected"],
          glyph: "rowCheckSign",
          style: { ...over(sign), color: facts.color("rowCheckMark", ON, "check", "color") },
        },
      ],
    },
  };
}

/// The three lines at the end of a row that can be moved, as far apart as the row lets the arrow of
/// a link stand from its end.
export function rowHandle(facts) {
  const mark = facts.probe(MOVED, "handle");
  const { trailing } = facts.case("list-row").parts.margins;
  const line = round(mark.area / (3 * mark.width));
  const endOf = (id, one) => round(facts.frame(id).width - trailing - one.x - one.width);
  return {
    source: "listCell",
    root: {
      name: "handle",
      source: "measured",
      style: { direction: "column", justifyContent: "spaceBetween", shrink: 0, width: mark.width, height: mark.height, marginStart: trailing, marginEnd: endOf(MOVED, mark), marginTop: aside(facts, MOVED, mark) },
      when: [{ if: ["variant:table"], style: { marginEnd: endOf(TABLE_MOVED, facts.probe(TABLE_MOVED, "handle")) } }],
      parts: [0, 1, 2].map((at) => ({ name: `line-${at}`, style: { height: line, borderRadius: line / 2, background: facts.color("rowHandle", MOVED, "handle", "color") } })),
    },
  };
}
