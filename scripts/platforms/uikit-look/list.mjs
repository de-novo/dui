// A row of a UIKit list: UIListContentConfiguration in a cell, with the arrow of a disclosure
// accessory. The places, fonts and colors of the texts are the labels' answers.
import { round } from "../look-facts.mjs";
import { sideChevron } from "../shapes.mjs";
import { label, text, tinted, type, unmeasured } from "./shared.mjs";

const PLAIN = "list-row";
const end = ({ x, width }) => x + width;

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
  return {
    source: "listCell",
    open: [
      { if: ["has:chevron"], what: "The arrow is our own drawing from plain geometry at the measured box and stroke" },
      unmeasured("The space before accessories other than the arrow", "slot:trailing"),
      unmeasured("A disabled row", "disabled"),
    ],
    root: {
      name: "row",
      source: "measured",
      style: { alignItems: "center", width: "fill", minHeight: height, paddingStart: title.frame.x, paddingEnd: side, paddingY: round((height - title.frame.height) / 2), ...type(facts, "listTitle", title) },
      when: [
        { if: ["selected"], style: { background: facts.color("listSelected", "list-row-selected", "background", "color") } },
      ],
      parts: [
        { name: "background", only: ["slot:background"], style: { position: "absolute", left: 0, top: 0, right: 0, bottom: 0 }, slot: "background" },
        { name: "leading", style: { marginEnd: round(beside.frame.x - end(picture)), color: tinted(facts, "listIcon", "list-row.image", "icon") }, when: [{ if: ["variant:suggestion"], style: { color: "$label" } }], slot: "leading" },
        {
          name: "texts",
          style: { direction: "column", grow: 1, shrink: 1, minWidth: 0 },
          parts: [
            text("title", "title", { lineHeight: title.frame.height }),
            { name: "content", slot: "content" },
            { name: "supporting-text", style: { ...type(facts, "listDetail", detail), lineHeight: detail.frame.height, marginTop: round(detail.frame.y - above.frame.y - above.frame.height) }, slot: "supporting-text" },
          ],
        },
        text("value", "value", type(facts, "listDetail", value)),
        { name: "trailing", slot: "trailing" },
        {
          name: "chevron",
          only: ["has:chevron"],
          glyph: "listChevron",
          style: { width: mark.width, height: mark.height, marginEnd: round(width - side - end(mark)), color: facts.color("listChevronColor", "list-row.chevron", "chevron", "color") },
        },
      ],
    },
  };
}
