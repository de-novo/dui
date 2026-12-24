// The rule editor: a row for each condition over a line, with the buttons that remove and add
// a row at its end. Its controls stand in a row as the variant `condition` of their kind;
// `condition-fixed` is that of a menu in an editor whose rows cannot be changed.
import { minus, plus } from "../shapes.mjs";
import { round } from "./facts.mjs";
import { DRAWN, placed } from "./marks.mjs";

const EDITOR = "rule-editor";
const IN_ROW = "variant:condition|condition-fixed";
const ROW = 32;
/// Where the host put the menu of the first row.
const MENU = { x: 7, width: 74 };

/// Adds a variant to a look that stands on its own.
const varied = (look, ...entries) => {
  look.root.when = [...(look.root.when ?? []), ...entries];
  return look;
};

/// The label of a row, whose text stands one point above the middle.
export const conditionLabel = (look, facts) =>
  varied(look, { if: [IN_ROW], style: { position: "relative", top: -1, color: facts.color("ruleText", EDITOR, "ink", "color") } });

export const conditionField = (look) => varied(look, { if: [IN_ROW], style: { height: 18 } });

export function conditionMenu(look, facts) {
  const ink = facts.color("ruleMenuText", EDITOR, "menuInk", "color");
  varied(look, { if: [IN_ROW], style: { background: facts.color("ruleButton", EDITOR, "add", "color"), color: ink } });
  // The arrows stand a little further in than those of a menu that stands alone.
  const [arrows, alone] = [facts.probe(EDITOR, "menuArrows"), facts.probe("drop-down-list-small", "arrow")];
  const further = round(MENU.x + MENU.width - arrows.bottomX - (facts.frame("drop-down-list-small").width - alone.bottomX));
  const style = { marginEnd: further, color: ink };
  look.root.parts = look.root.parts.map((part) => (part.glyph ? { ...part, only: [...part.only, "!variant:condition-fixed"], when: [...part.when, { if: ["variant:condition"], style }] } : part));
  return look;
}

function button(facts, name, draw) {
  const [box, mark] = [facts.probe(EDITOR, name), facts.probe(EDITOR, `${name}Mark`)];
  const glyph = `rule-${name}`;
  const { width } = facts.frame(EDITOR);
  const corner = Math.sqrt(Math.max(0, (box.width * box.height - box.area) / (4 - Math.PI)));
  return {
    name,
    source: "measured",
    only: ["!has:fixed"],
    style: {
      position: "absolute", right: round(width - box.x - box.width), top: box.y, width: box.width, height: box.height,
      borderRadius: round(corner), background: facts.color("ruleButton", EDITOR, "add", "color"),
    },
    parts: [{ name: `${name}-mark`, source: "measured", glyph, style: { ...placed(facts, glyph, mark, draw(mark), box), color: facts.color("ruleMark", EDITOR, "addMark", "color") } }],
  };
}

export function ruleEditor() {
  return {
    source: "rules",
    hands: ["inactive", "number:fixed"],
    root: { name: "editor", source: "measured", style: { width: "fill", direction: "column" }, parts: [{ name: "rows", style: { direction: "column", alignItems: "stretch" }, slot: "content" }] },
  };
}

/// A row stands further in for each level of the conditions around it.
export function ruleRow(facts) {
  const line = facts.probe(EDITOR, "line");
  return {
    source: "rules",
    defaults: { depth: 0 },
    open: [{ if: ["!has:fixed"], ...DRAWN("The minus and the plus") }],
    root: {
      name: "row",
      source: "measured",
      style: { position: "relative", alignItems: "center", width: "fill", height: ROW, paddingStart: { times: "depth", dp: 30, plus: 7 } },
      parts: [
        { name: "line", source: "measured", style: { position: "absolute", left: 0, right: 0, top: line.y, height: line.height, background: facts.color("ruleLine", EDITOR, "line", "color") } },
        { name: "controls", style: { alignItems: "center", gap: 6 }, slot: "content" },
        button(facts, "remove", (mark) => minus(mark, "drawn")),
        button(facts, "add", (mark) => plus(mark, "drawn")),
      ],
    },
  };
}
