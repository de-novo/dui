// A row of a UIKit list: UIListContentConfiguration in a cell, with the arrow of a disclosure
// accessory. The places, fonts and colors of the texts are the labels' answers. A row of a
// UITableView also has the ground and the line that its table gives it, by the table's style.
import { round } from "../look-facts.mjs";
import { sideChevron } from "../shapes.mjs";
import { rowBackgrounds, rowContents } from "./list-content.mjs";
import { indentation, openArrows, rowArrows } from "./outline.mjs";
import { sectionedRow } from "./sections.mjs";
import { label, text, tinted, type, unmeasured } from "./shared.mjs";
import { rooms } from "./row-accessories.mts";
import { chosenGround, editSign, rowEdges, rowGrounds, rowInsetLine, rowLine } from "./tables.mjs";

const PLAIN = "list-row";
const end = ({ x, width }) => x + width;
const BADGE_AFTER_ARROW = 10;
const VALUE_BEFORE_ARROW = 12;

/// The badge of SwiftUI at the end of a row, after the arrow: a text, or one on a capsule.
function badge(facts) {
  const id = "list.inset-grouped.badges";
  const [plain, written, capsule] = ["words.badge.3", "badge.3", "badge.2"].map((name) => facts.probe(id, name));
  const room = end(capsule) - plain.x + plain.bearing;
  const { fontSize } = plain;
  if (written.width !== plain.width) throw new Error("the badge has more than its text");
  return {
    name: "badge",
    only: ["slot:badge"],
    style: { fontSize, color: facts.color("listBadgeText", id, "words.badge.3", "color"), whiteSpace: "nowrap", shrink: 0 },
    when: [
      { if: ["has:chevron"], style: { marginStart: BADGE_AFTER_ARROW } },
      {
        if: ["has:prominentBadge"],
        style: { height: capsule.height, borderRadius: capsule.height / 2, alignItems: "center", paddingX: round((capsule.width - room) / 2), background: facts.color("listBadge", id, "badge.2", "color"), color: "#ffffff" },
      },
    ],
    slot: "badge",
  };
}

export function listRow(facts) {
  const { width, height } = facts.frame(PLAIN);
  const title = label(facts, PLAIN, "Title");
  const detail = label(facts, "list-row.subtitle", "Detail");
  const above = label(facts, "list-row.subtitle", "Title");
  const value = label(facts, "list-row.value", "Detail");
  const [picture] = facts.case("list-row.image").parts.pictures;
  const beside = label(facts, "list-row.image", "Title");
  const mark = facts.probe("list-row.chevron", "chevron");
  facts.glyph("listChevron", sideChevron(mark, "right", "drawn"));
  const side = round(width - end(value.frame));
  const { top: paddingY } = facts.case(PLAIN).parts.margins;
  const chosen = chosenGround(facts);
  const { after, start } = rooms(facts);
  const leading = (name, more = {}) => ({ name, style: { ...more, marginEnd: round(beside.frame.x - end(picture)), color: tinted(facts, "listIcon", "list-row.image", "icon") }, slot: name });
  const [content, ground] = [rowContents(facts), rowBackgrounds(facts)];
  return {
    source: "listCell",
    // The controls of a form fill their row: the label at its start, the control at its end.
    hands: ["number:inRow=1", "number:monochrome"],
    open: [
      { if: ["has:chevron"], what: "The arrow is our own drawing from plain geometry at the measured box and stroke" },
      unmeasured("The space before accessories other than the arrow", "slot:trailing"),
      unmeasured("A disabled row", "disabled"),
      openArrows,
    ],
    root: {
      name: "row",
      source: "measured",
      style: { alignItems: "center", width: "fill", minHeight: height, paddingStart: title.frame.x, paddingEnd: side, paddingY, ...type(facts, "listTitle", title) },
      when: [
        ...rowGrounds(facts),
        sectionedRow(facts),
        ...ground.under,
        { if: ["selected", "!has:unmarked", "!slot:background"], style: { background: facts.color("listSelected", "list-row-selected", "background", "color") } },
        { if: ["pressed", "!has:unmarked"], style: { background: facts.color("listSelected", "list-row-pressed", "background", "color") } },
        ...ground.over,
        ...content.root,
      ],
      parts: [
        { name: "background", only: ["slot:background"], style: { position: "absolute", left: 0, top: 0, right: 0, bottom: 0 }, when: [chosen.own], slot: "background" },
        chosen.above,
        ...rowEdges(facts, title.frame.x),
        rowInsetLine(facts, title.frame.x),
        editSign(facts, title.frame.x),
        // An accessory of a cell stays where it is when the content is indented.
        { ...leading("leading-accessory", { gap: round(after + title.frame.x - start) }), when: content.leading },
        indentation(facts),
        { ...leading("leading"), when: [{ if: ["variant:suggestion"], style: { color: "$label" } }, ...content.leading] },
        {
          name: "rest",
          style: { position: "relative", alignItems: "center", alignSelf: "stretch", grow: 1, shrink: 1, minWidth: 0 },
          parts: [
            {
              name: "texts",
              style: { direction: "column", grow: 1, shrink: 1, minWidth: 0 },
              when: content.texts,
              parts: [
                { ...text("title", "title", { lineHeight: title.frame.height }), when: content.title },
                { name: "content", slot: "content" },
                { name: "supporting-text", style: { ...type(facts, "listDetail", detail), lineHeight: detail.frame.height, marginTop: round(detail.frame.y - above.frame.y - above.frame.height) }, when: content.supporting, slot: "supporting-text" },
              ],
            },
            { ...text("value", "value", type(facts, "listDetail", value)), when: [{ if: ["has:chevron"], style: { marginEnd: VALUE_BEFORE_ARROW } }] },
            { name: "trailing", slot: "trailing" },
            {
              name: "chevron",
              only: ["has:chevron"],
              glyph: "listChevron",
              style: { width: mark.width, height: mark.height, marginEnd: round(width - side - end(mark)), color: facts.color("listChevronColor", "list-row.chevron", "chevron", "color") },
            },
            badge(facts),
            ...rowArrows(facts),
            rowLine(facts, side, paddingY),
          ],
        },
      ],
    },
  };
}
