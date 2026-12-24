// The accessories of a list cell (UICellAccessory). Each stands in the middle of a room of its own: 24
// points, as wide as itself, or as wide as the application says. The rooms begin eight points from the
// sides of the cell, further in than its text, so one at the start reaches back over that margin.
import { round } from "../look-facts.mjs";
import { check, chevronsApart, circledI, disc, sideChevron } from "../shapes.mjs";
import { label, tinted } from "./shared.mjs";
import { editMark } from "./tables.mjs";
import type { Box, Condition, Facts, Glyph, Look, Mark, Style } from "./look-types.mts";

const [TWO, DETAIL, POP_UP, START] = ["accessories-two", "accessories-detail", "accessories-pop-up", "accessories-start-two"].map((name) => `list-row.${name}`);
const own = (name: string) => `list-row.reserved-${name}-actual`;
const picture = (facts: Facts, id: string, at = 0): Box => facts.case(id).parts.pictures[at];
const middleOf = ({ x, width }: Pick<Box, "x" | "width">) => x + width / 2;

/// What the cell itself gives: the usual room, the first room at the start, and the space after each.
interface Rooms { usual: number; start: number; after: number; end: number }
/// The drawing of an accessory of the system: the picture it stands in, its own width and its color.
interface Drawn { id: string; mark: Box; middle: number; width: number; isNarrow?: boolean; glyph: Glyph; color: string }

export function rooms(facts: Facts): Rooms {
  const { x, width } = picture(facts, own("multiselect"));
  const after = round(label(facts, own("multiselect"), "Title").frame.x - x - width);
  return { usual: round(label(facts, START, "Title").frame.x - label(facts, "list-row.choose", "Title").frame.x - after), start: x, after, end: facts.case("list-row").parts.margins.trailing };
}

/// The room of an accessory without its width: how far from what stands before it.
const beside = (facts: Facts, { start, end }: Pick<Rooms, "start" | "end">): { first: number; next: number } => ({ first: round(start - label(facts, "list-row", "Title").frame.x), next: end });

/// The place of ink in its room: as far off its middle, and off that of the row, as measured.
const inked = (facts: Facts, { id, mark, middle }: Drawn): Style => {
  const [across, down]: number[] = [round(2 * (middleOf(mark) - middle)), round(2 * (mark.y + mark.height / 2) - facts.frame(id).height)];
  return { width: mark.width, height: mark.height, shrink: 0, ...(across ? { marginStart: across } : {}), ...(down ? { marginTop: down } : {}) };
};

/// The marks of the system: the room each takes, its drawing and its color.
function marks(facts: Facts): Record<string, Drawn> {
  const arrow = facts.probe(TWO, "chevron");
  // An arrow has more room than its picture; it ends where the rooms end.
  const right = facts.frame(TWO).width - rooms(facts).end;
  const narrow = (id: string, at = 0): number => round(2 * (right - middleOf(picture(facts, id, at))));
  const wide = (id: string) => picture(facts, id).width;
  const tick = facts.probe(own("checkmark"), "chevron");
  const info = facts.probe(DETAIL, "chevron");
  // The picture shows the end of the circle, whose middle is known by its highest place.
  const circle: Mark = { ...info, x: info.topX - info.height / 2, width: info.height };
  const disclosure: Drawn = { id: TWO, mark: arrow, middle: middleOf(picture(facts, TWO, 1)), width: narrow(TWO, 1), isNarrow: true, glyph: sideChevron(arrow, "right", "drawn"), color: facts.color("accessoryArrow", TWO, "chevron", "color") };
  const color = tinted(facts, "accessoryCheck", own("checkmark"), "chevron", "color");
  return {
    disclosure,
    outline: { ...disclosure, color },
    "pop-up": { id: POP_UP, mark: facts.probe(POP_UP, "chevron"), middle: middleOf(picture(facts, POP_UP)), width: narrow(POP_UP), isNarrow: true, glyph: chevronsApart(facts.probe(POP_UP, "chevron"), "drawn"), color: facts.color("accessoryPopUp", POP_UP, "chevron", "color") },
    checkmark: { id: own("checkmark"), mark: tick, middle: middleOf(picture(facts, own("checkmark"))), width: wide(own("checkmark")), glyph: check(tick, "drawn"), color },
    detail: { id: DETAIL, mark: circle, middle: middleOf(picture(facts, DETAIL)), width: wide(DETAIL), glyph: circledI(circle, "drawn"), color: tinted(facts, "accessoryDetail", DETAIL, "chevron", "color") },
  };
}

const named = (name: string) => `accessory${name.split("-").map((word) => word[0].toUpperCase() + word.slice(1)).join("")}`;

export function rowAccessory(facts: Facts): Look {
  const all = Object.entries(marks(facts));
  const edits = ["delete", "insert"];
  const full = picture(facts, own("delete")).width;
  for (const [name, { glyph }] of all) facts.glyph(named(name), glyph);
  const { usual, ...sides } = rooms(facts);
  const { first, next } = beside(facts, sides);
  const only = (name: string) => `variant:${name}`;
  const said = label(facts, own("label"), "Two");
  return {
    source: "listCell",
    open: [{ if: ["variant:disclosure|outline|pop-up|checkmark|detail|delete|insert"], what: "Every mark is our own drawing from plain geometry at the measured box and stroke" }],
    root: {
      name: "accessory",
      source: "measured",
      style: { position: "relative", shrink: 0, alignItems: "center", justifyContent: "center", marginStart: next },
      when: [
        { if: [`variant:${all.filter(([, one]) => !one.isNarrow).map(([name]) => name).join("|")}`], style: { width: usual } },
        ...all.flatMap(([name, { width, isNarrow }]) => [...(isNarrow ? [{ if: [only(name)], style: { width } }] : []), { if: [only(name), "has:own-width"], style: { width } }]),
        ...edits.map((name) => ({ if: [only(name)], style: { width: usual, marginStart: first } })),
        { if: [`variant:${edits.join("|")}`, "has:own-width"], style: { width: full } },
        { if: ["has:leading"], style: { marginStart: first } },
        { if: ["has:reserved"], style: { width: { times: "reserved", dp: 1 } } },
        { if: ["variant:label"], style: { color: facts.color("accessoryLabel", own("label"), "chevron", "color"), lineHeight: said.frame.height } },
      ],
      parts: [
        ...all.map(([name, one]) => ({ name: "mark", only: [only(name)], glyph: named(name), style: { ...inked(facts, one), color: one.color } })),
        ...edits.map((name) => ({ ...editMark(facts, name), only: [only(name)] })),
        { name: "content", only: ["variant:label|view"], style: { shrink: 0, alignItems: "center" }, slot: "content" },
      ],
    },
  };
}
