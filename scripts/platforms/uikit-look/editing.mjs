// What stands beside a row while its list is edited: the disc that deletes it or inserts another one
// (`editing` with `delete` or `insert`), the circle before a row that can be chosen (`choose`, and
// `chosen` for a chosen one), and the handle that moves it (`reorder`). Each takes the row aside by
// the same width.
import { round } from "../look-facts.mjs";
import { check, disc, minus, plus, ring, strokes } from "../shapes.mjs";
import { label } from "./shared.mjs";
import { TABLE } from "./tables.mjs";

const cover = { position: "absolute", left: 0, top: 0, right: 0, bottom: 0 };
/// The SwiftUI list whose second row is chosen, and the one whose rows can be moved.
const [CHOOSE, MOVE] = ["list.plain.edit-choose", "list.plain.edit-move"];

/// How far each sign takes the content of a row aside. `start` is where a row begins.
export const aside = (facts, start) => round(label(facts, `${TABLE.plain}.delete`, "Title").frame.x - start);
const middle = ({ y, height }) => y + height / 2;
/// The place of a sign in its row, by how far its middle is from that of the row.
const placeOf = (mark, start, off) => ({ position: "absolute", left: round(mark.x - start), top: "50%", marginTop: round(off - mark.height / 2), width: mark.width, height: mark.height });

/// The disc before a row that deletes it, or that inserts another one. The row moves aside for
/// it, and as far without one.
export function editSign(facts, start) {
  const [gone, added] = [`${TABLE.plain}.delete`, `${TABLE.plain}.insert`];
  const mark = facts.probe(gone, "disc", "dark");
  const signs = { delete: [gone, minus, "tableDelete"], insert: [added, plus, "tableInsert"] };
  facts.glyph("editDisc", disc(mark, "drawn"));
  const parts = Object.entries(signs).map(([name, [id, shape, token]]) => {
    const sign = facts.probe(id, "sign");
    const glyph = `edit${name[0].toUpperCase()}${name.slice(1)}`;
    facts.glyph(glyph, shape(sign, "drawn"));
    return {
      name,
      only: [`has:${name}`],
      style: placeOf(mark, start, middle(mark) - middle(label(facts, gone, "Title").frame)),
      parts: [
        { name: "disc", glyph: "editDisc", style: { ...cover, color: facts.color(token, id, "disc", "color") } },
        { name: "sign", glyph, style: { position: "absolute", left: round(sign.x - mark.x), top: round(sign.y - mark.y), width: sign.width, height: sign.height, color: facts.color("editSign", id, "sign", "color") } },
      ],
    };
  });
  return {
    name: "edit",
    only: ["has:editing"],
    style: { position: "relative", alignSelf: "stretch", shrink: 0, width: aside(facts, start) },
    parts,
  };
}

/// The circle before a row that can be chosen, and the disc with a check in its place.
export function chooseSign(facts, start) {
  const [open, chosen, sign] = ["edit.0", "edit.1", "editInk.1"].map((name) => facts.probe(CHOOSE, name));
  const [first] = facts.case(CHOOSE).parts.places.rows;
  facts.glyph("chooseCircle", ring(open, "drawn"));
  facts.glyph("chooseDisc", disc(chosen, "drawn"));
  facts.glyph("chooseCheck", check(sign, "drawn"));
  const place = placeOf(open, start, middle(open) - middle(first));
  return {
    name: "choose",
    only: ["has:choose"],
    style: { position: "relative", alignSelf: "stretch", shrink: 0, width: aside(facts, start) },
    parts: [
      { name: "circle", only: ["!has:chosen"], glyph: "chooseCircle", style: { ...place, color: "$tertiaryLabel" } },
      {
        name: "chosen",
        only: ["has:chosen"],
        style: place,
        parts: [
          { name: "disc", glyph: "chooseDisc", style: { ...cover, color: "$tint" } },
          { name: "check", glyph: "chooseCheck", style: { position: "absolute", left: round(sign.x - chosen.x), top: round(sign.y - chosen.y), width: sign.width, height: sign.height, color: "#ffffff" } },
        ],
      },
    ],
  };
}

/// The three lines at the end of a row that the user can move. `side` is the room at the end of the
/// rows of a section.
export function moveHandle(facts, side) {
  const mark = facts.probe(MOVE, "edit.0");
  const [row] = facts.case(MOVE).parts.places.rows;
  facts.glyph("moveHandle", strokes(mark, 3, "drawn"));
  return {
    name: "handle",
    only: ["has:reorder"],
    glyph: "moveHandle",
    style: { shrink: 0, width: mark.width, height: mark.height, marginStart: side, marginEnd: round(row.x + row.width - mark.x - mark.width - side), color: "$tertiaryLabel" },
  };
}
