// The disclosure triangle: AppKit's button alone, and as `group` the group of SwiftUI, which sets
// the triangle before its label and shows its content below once it is open.
import { chevron } from "../shapes.mjs";
import { round } from "./facts.mjs";
import { DRAWN, placed } from "./marks.mjs";
import { text } from "./shared.mjs";

const [ALONE, GROUP] = ["expander-regular", "expander.group"];
const IN_GROUP = "variant:group";

/// The triangle, right while closed and down while open. AppKit draws it alike at every size.
function marks(facts, id, only, name) {
  const color = facts.color(name, id, "mark", "color");
  const dimmed = facts.color(`${name}Disabled`, `${id}-disabled`, "mark", "color");
  return [["", "right", "!expanded"], ["-expanded", "down", "expanded"]].map(([state, direction, when]) => {
    const mark = facts.probe(`${id}${state}`, "mark");
    const glyph = `${name}-${direction}`;
    return {
      name: `mark-${direction}`,
      source: "measured",
      only: [only, when],
      glyph,
      style: { ...placed(facts, glyph, mark, chevron(mark, direction, "drawn")), color },
      when: [{ if: ["disabled"], style: { color: dimmed } }],
    };
  });
}

export function expander(facts) {
  const { width, height } = facts.frame(ALONE);
  const row = facts.frame(GROUP).height;
  return {
    source: "disclosure",
    open: [DRAWN("The triangle")],
    root: {
      name: "expander",
      source: "measured",
      style: { position: "relative", direction: "column", width: "fill", color: "$label", fontSize: 13 },
      when: [{ if: [`!${IN_GROUP}`], style: { width, height } }],
      parts: [
        ...marks(facts, ALONE, `!${IN_GROUP}`, "disclosure"),
        ...marks(facts, GROUP, IN_GROUP, "groupDisclosure"),
        {
          name: "header",
          source: "measured",
          only: [IN_GROUP],
          style: { alignItems: "center", height: row, paddingStart: round(facts.probe(GROUP, "title").x - 1) },
          when: [{ if: ["disabled"], style: { color: facts.color("groupTitleDisabled", `${GROUP}-disabled`, "title", "color") } }],
          parts: [text("title", "title")],
        },
        { name: "content", only: [IN_GROUP, "expanded"], style: { direction: "column", alignItems: "center" }, slot: "content" },
      ],
    },
  };
}
