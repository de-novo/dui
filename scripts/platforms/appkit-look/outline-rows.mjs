// Rows that hold others: those of SwiftUI (`outline`) and of AppKit's outline view (`tree`). The
// first column goes in by how deep a row stands, and an arrow stands before a row with others in it.
import { chevron } from "../shapes.mjs";
import { round } from "./facts.mjs";
import { placed } from "./marks.mjs";

const TREE = "has:tree";
const SIDEBAR = "variant:source-list";
/// A row with others under it, closed and open.
const ROWS = { right: "table-columns-closed", down: "table-columns-open" };

const parts = (facts, id) => facts.case(id).parts;
const firstLabel = (facts, id, name) => parts(facts, id).labels.find(({ text }) => text === name).frame.x;

/// How far a row goes in from the one that holds it, unless the application says how far.
export const perLevel = (facts) => parts(facts, "table-outline").perLevel;
const depthIn = (plus) => ({ times: ["depth", "per-level"], plus });
const sidebarIn = (facts, plus) => ({ times: "depth", dp: parts(facts, "table.source-list-outline").perLevel, plus });
/// The columns of an outline view keep their widths: what goes in takes its room from the cell.
const less = ({ times, dp = 1, plus }) => ({ times, dp: -dp, plus: -plus });
/// A sidebar goes in less, which the default of the number does not tell.
const ofSidebar = [TREE, SIDEBAR, "!has:per-level"];

/// How much further in the texts of the first column stand than in a table without such rows.
const roomFor = (facts, style, name = "Beta") => firstLabel(facts, `table${style}-outline`, name) - firstLabel(facts, `table${style}`, name);

/// The title of the first column goes in with the rows.
export function outlineTitle(facts) {
  const goIn = (conditions, room) => ({ if: ["first", TREE, ...conditions], style: { marginStart: room, marginEnd: -room } });
  const room = roomFor(facts, "");
  // Measured in the pictures, where AppKit names no place: the ink of the title moves by this.
  return [{ if: ["has:outline", "first"], style: { marginStart: room } }, goIn([], room), goIn(["variant:plain"], 10), goIn(["is:per-level=0"], 0)];
}

export function outlineCell(facts) {
  const [room, plain] = ["", ".plain"].map((style) => roomFor(facts, style));
  const go = (conditions, by) => ({ if: ["first", ...conditions], style: { marginStart: by, marginEnd: less(by) } });
  return [
    { if: ["first", "has:outline"], style: { marginStart: depthIn(room) } },
    go([TREE], depthIn(room)),
    go([TREE, "variant:plain"], depthIn(plain)),
    go(ofSidebar, sidebarIn(facts, room)),
    // An outline whose rows do not go in leaves no room for the arrows either.
    { if: ["first", TREE, "is:per-level=0"], style: { marginStart: 0, marginEnd: 0 } },
  ];
}

/// The arrow before a row that holds others. AppKit can leave the arrows of all rows at the start.
export function outlineArrows(facts) {
  const plain = facts.probe("table.plain-outline", "arrowOpen").x - facts.probe("table.full-width-outline", "arrowOpen").x;
  return Object.entries(ROWS).map(([direction, id]) => {
    const mark = facts.probe(id, "arrow");
    const { rows, columns } = parts(facts, id);
    const glyph = `table-row-${direction}`;
    const at = placed(facts, glyph, { ...mark, x: mark.x - columns[0].x, y: mark.y - rows[1].y }, chevron(mark, direction, "drawn"));
    const probe = direction === "down" ? "arrowOpen" : "arrowClosed";
    const [tree, treeRow] = [facts.probe("table-outline", probe), parts(facts, "table-outline").rows[direction === "down" ? 1 : 4]];
    return {
      name: "arrow",
      source: "measured",
      only: ["has:children", "first", direction === "down" ? "expanded" : "!expanded"],
      glyph,
      style: { ...at, left: depthIn(at.left), color: facts.color("outlineArrow", id, "arrow", "color") },
      when: [
        // AppKit draws it a little lower than SwiftUI does.
        { if: [TREE], style: { top: round(at.top + tree.y - treeRow.y - mark.y + rows[1].y) } },
        { if: [TREE, "variant:plain"], style: { left: depthIn(round(at.left + plain)) } },
        { if: ofSidebar, style: { left: sidebarIn(facts, at.left) } },
        { if: [TREE, SIDEBAR], style: { color: facts.color("sidebarOutlineArrow", "table.source-list-outline", probe, "color") } },
        { if: [TREE, "selected", "focused", "!inactive"], style: { color: "$onAccent" } },
        { if: ["has:arrows-at-start"], style: { left: at.left } },
        { if: ["has:arrows-at-start", "variant:plain"], style: { left: round(at.left + plain) } },
      ],
    };
  });
}
