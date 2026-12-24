// The column browser: columns beside each other with a line after each, and rows whose arrow
// says that they lead to the next column. A browser that a delegate fills by cells
// (`cells`) draws the plain rows of older systems. A column that nothing has filled yet (`empty`)
// has a line only in a browser that has titles or keeps its columns apart.
import { sideChevron, triangle } from "../shapes.mjs";
import { round } from "./facts.mjs";
import { corner } from "./splits.mjs";

const PLAIN = "column-browser";
const CHOSEN = "column-browser-chosen";
const TITLED = "column-browser-titled";
const CELLS = "column-browser.cells";
const cells = ["variant:cells"];
/// The columns stand apart, each with a line of its own.
const APART = "titled|separated-columns";

export function columnBrowser(facts) {
  const titled = facts.probe(TITLED, "line");
  const wide = facts.frame(TITLED).width;
  return {
    source: "browser",
    // Cells without a delegate of their own differ in their rows alone.
    plain: ["cells"],
    hands: ["variant", "inactive", "number:titled", "number:separated-columns"],
    open: [{ if: ["has:titled"], what: "The titles over the columns: AppKit keeps their room and writes none" }],
    root: {
      name: "browser",
      source: "measured",
      style: { width: "fill", height: "fill", background: "$textBackground", color: "$controlText" },
      // Three columns share the width that the gaps between them leave.
      when: [{ if: ["has:titled"], style: { paddingTop: titled.y } }, { if: [`has:${APART}`], style: { gap: round((wide - 3 * (titled.x + titled.width)) / 2) } }],
      parts: [{ name: "columns", repeat: "slot:content", style: { grow: 1, flexBasis: 0, minWidth: 0, direction: "row", alignItems: "stretch" }, parts: [{ name: "column", style: { grow: 1, minWidth: 0, direction: "column" }, slot: "item", stretch: true }] }],
    },
  };
}

export function browserColumn(facts) {
  const chosen = facts.probe(CHOSEN, "chosen");
  const row = facts.probe(CHOSEN, "chosen").height;
  return {
    source: "browser",
    hands: ["variant", "focused", "inactive"],
    root: {
      name: "column",
      source: "measured",
      style: { position: "relative", direction: "column", width: "fill", grow: 1, paddingTop: chosen.y - row, paddingStart: chosen.x, paddingEnd: chosen.x + 1 },
      when: [{ if: cells, style: { paddingTop: 0, paddingStart: 0, paddingEnd: 0 } }],
      parts: [
        // AppKit rounds the end of a column up: a line that ends just under half a point past the
        // exact place is drawn there.
        { name: "line", source: "measured", style: { position: "absolute", top: 0, bottom: 0, right: -0.49, width: 1, background: facts.color("browserLine", PLAIN, "line", "color") }, when: [{ if: ["has:empty", `!has:${APART}`], style: { width: 0 } }] },
        { name: "rows", style: { direction: "column" }, slot: "content" },
      ],
    },
  };
}

/// The arrow of a row at the place the host measured it, from the row's top right.
function arrow(facts, { name, id, probe, row, draw, only, colors }) {
  const mark = facts.probe(id, probe);
  facts.glyph(name, draw(mark));
  const width = facts.probe(id, "line").x;
  const [plain, chosen] = colors;
  return {
    name: "arrow",
    source: "measured",
    glyph: name,
    only: ["has:children", ...only],
    style: { position: "absolute", top: round(mark.y - row.y), right: round(width - mark.x - mark.width - row.x), width: mark.width, height: mark.height, color: plain },
    when: chosen,
  };
}

export function browserRow(facts) {
  const color = (token, id, probe) => facts.color(token, id, probe, "color");
  const chosen = facts.probe(CHOSEN, "chosen");
  const lit = ["selected", "focused", "!inactive"];
  return {
    source: "browser",
    root: {
      name: "row",
      source: "measured",
      style: {
        position: "relative", width: "fill", height: chosen.height, paddingStart: 8, whiteSpace: "nowrap", borderRadius: corner(facts, CHOSEN, "chosen", 4, "light"),
        // The text stands at the top of the row.
        alignItems: "start", color: color("browserInk", PLAIN, "ink"), fontSize: 13,
      },
      when: [
        { if: ["selected"], style: { background: "$unemphasizedSelectedContent", color: color("browserChosenInk", CHOSEN, "chosenInk") } },
        { if: lit, style: { background: "$selectedContent", color: "$onAccent" } },
        { if: cells, style: { height: 16, paddingStart: 0, borderRadius: 0, alignItems: "center" } },
      ],
      parts: [
        { name: "icon", source: "measured", only: ["slot:icon"], style: { marginEnd: 2, alignSelf: "center" }, slot: "icon" },
        { name: "label", style: { shrink: 1, minWidth: 0, overflow: "hidden" }, slot: "label" },
        arrow(facts, {
          name: "browser-step", id: CHOSEN, probe: "chosenArrow", row: { x: chosen.x, y: chosen.y }, draw: (mark) => sideChevron(mark, "right", "drawn"), only: [`!${cells}`],
          colors: [color("browserArrow", PLAIN, "arrow"), [{ if: ["selected"], style: { color: color("browserChosenArrow", CHOSEN, "chosenArrow") } }, { if: lit, style: { color: "$onAccent" } }]],
        }),
        arrow(facts, { name: "browser-cell-step", id: CELLS, probe: "chosenArrow", row: { x: 0, y: 16 }, draw: (mark) => triangle(mark, "right", "drawn"), only: cells, colors: [color("browserInk", PLAIN, "ink"), []] }),
      ],
    },
  };
}
