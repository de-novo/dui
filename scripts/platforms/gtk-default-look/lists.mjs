// Rows in lists, tables and trees of GTK's own theme.
import { sortMarks } from "../../../target/look-tools/look-facts.cjs";
import { look, mark } from "../gtk-look/shared.mjs";
import { handing, rowLine, treeItem as plainTreeItem } from "../gtk-look/lists.mjs";

/// A view is a little darker in a window that is not active.
const faded = { if: ["inactive"], style: { background: "$viewInactive" } };

export function list(facts) {
  facts.paint("list", "view", "$viewInactive", { inactive: true });
  return handing(look({
    name: "list",
    style: { direction: "column", width: "fill", background: facts.paint("list", "view", "$view"), color: "$viewText" },
    when: [faded],
    parts: [{ name: "items", style: { direction: "column" }, slot: "content" }],
  }), "lines");
}

const rowColors = (facts) => [
  { if: ["hovered"], style: { background: facts.paint("list-row-hovered", "fill", "$viewText/0.04", { ground: "$view" }) } },
  { if: ["selected"], style: { background: facts.paint("list-row-selected", "fill", "$accent"), color: facts.ink("list-row-selected", "label", "$onAccent") } },
  { if: ["selected", "hovered"], style: { background: facts.paint("list-row-selected-hovered", "fill", "$text/0.1 over $accent") } },
];

/// A chosen row of a view without the focus is gray, like that of a table.
const viewRow = (facts) => [
  { if: ["variant:view", "selected"], style: { background: "$tableSelected", color: facts.ink("list-view", "label", "$onAccent", 1) } },
  { if: ["variant:view", "selected", "inactive"], style: { background: "$tableSelectedInactive" } },
  { if: ["variant:view", "selected", "focused"], style: { background: "$accent" } },
];

export const listRow = (facts) =>
  look({
    name: "row",
    type: "body",
    style: { alignItems: "center", width: "fill", padding: facts.label("list-row").frame.x, gap: 6, color: facts.ink("list-row", "label", "$viewText") },
    when: [...rowColors(facts), ...viewRow(facts), { if: ["disabled"], style: { color: facts.ink("list-row-disabled", "label", "$dimText") } }, { if: ["has:lines"], style: { marginBottom: 1 } }],
    parts: [
      { ...rowLine("$headLine", { bottom: -1 }), only: ["has:lines"] },
      { name: "leading", slot: "leading" },
      {
        name: "texts",
        style: { direction: "column", grow: 1, shrink: 1 },
        parts: [
          { name: "title", slot: "title" },
          { name: "content", style: { direction: "column" }, slot: "content" },
          { name: "supporting-text", style: { opacity: 0.55 }, slot: "supporting-text" },
        ],
      },
      { name: "trailing", slot: "trailing" },
    ],
  });

/// The columns share their width as in ../gtk-look/lists.mjs.
export const table = (facts) =>
  handing(look({
    name: "table",
    style: { direction: "column", width: "fill", background: facts.paint("table", "view", "$view"), color: "$viewText" },
    parts: [{ name: "content", style: { display: "table", tableLayout: "grow", width: "fill" }, slot: "content" }],
  }), "row-lines", "column-lines");

export const tree = (facts) =>
  look({
    name: "table",
    style: { direction: "column", width: "fill", background: facts.paint("tree", "view", "$view"), color: "$viewText" },
    parts: [{ name: "content", style: { direction: "column" }, slot: "content" }],
  });

const TREE = "variant:tree-header";
const HEAD = "variant:header|tree-header";
const ROW_LINED = ["has:row-lines", `!${HEAD}`];
const sorted = (name, glyph) => ({ ...mark(name, glyph), only: [TREE, `current:${name}`] });

/// A row of a column view. Each title has a line at its left and below it; the cells keep the
/// place of the line between them empty. GTK gives the columns whole points and ours share the
/// width evenly, so a text stays where its cell says.
export function tableRow(facts) {
  const [head, row, titles] = [facts.node("table", "header"), facts.node("table", "row"), facts.node("table", "button", 1)];
  const [first, second, cell] = [facts.label("table").frame, facts.label("table", 1).frame, facts.label("table", 2).frame];
  const edge = 1;
  if (second.x - titles.x !== first.x) throw new Error("the titles of a column view are not alike");
  const line = { background: facts.paint("table", "headerLine", "$headLine") };
  facts.shown("table", { columnLine: "$headLine", row: "$view" });
  facts.shown("tree", { headerLine: "$headLine", columnLine: "$headLine" });
  facts.paint("table", "row", "$viewInactive", { inactive: true });
  const item = [{ name: "item", style: { grow: 1 }, when: [{ if: ["variant:header"], style: { grow: 0 } }], slot: "item" }, sorted("ascending", "down"), sorted("descending", "up"), ...sortMarks(facts, { color: facts.paint("table-sorted-ascending", "sorted.color", "$headText") })];
  return look({
    name: "row",
    type: "body",
    style: { display: "table-row", height: row.height, color: facts.ink("table", "label", "$viewText", 4) },
    when: [
      { if: ["inactive", `!${HEAD}`], style: { background: "$viewInactive" } },
      { if: ["selected"], style: { background: facts.paint("table", "selected", "$tableSelected"), color: facts.ink("table", "label", "$onAccent", 2) } },
      { if: ["selected", "inactive"], style: { background: facts.paint("table", "selected", "$tableSelectedInactive", { inactive: true }) } },
      { if: ROW_LINED, style: { height: row.height + edge } },
      { if: ["variant:header"], type: "head", style: { height: head.height, color: facts.ink("table", "label", "$headText") } },
      { if: [TREE], type: "head", style: { display: "flex", width: "fill", height: facts.node("tree", "button").height, color: facts.ink("tree", "label", "$headText") } },
    ],
    parts: [
      {
        name: "cell",
        style: { display: "table-cell", verticalAlign: "middle", paddingX: cell.x, grow: 1, pixelSnapping: "auto" },
        when: [
          { if: ["current:kept"], style: { grow: 0 } },
          { if: ["!first"], style: { paddingStart: cell.x + edge } },
          { if: ROW_LINED, style: { paddingBottom: edge } },
          { if: [HEAD], style: { paddingStart: first.x, paddingBottom: edge } },
          { if: [TREE], style: { display: "flex", alignItems: "center", flexBasis: 0 } },
        ],
        repeat: "slot:content",
        parts: [
          { name: "edge", only: [HEAD], style: { position: "absolute", left: 0, right: 0, bottom: 0, height: edge, ...line } },
          { name: "side", only: [HEAD], style: { position: "absolute", left: 0, top: 0, bottom: 0, width: edge, ...line } },
          { name: "row-line", only: ROW_LINED, style: { position: "absolute", left: 0, right: 0, bottom: 0, height: edge, ...line } },
          { name: "column-line", only: ["has:column-lines", `!${HEAD}`, "!first"], style: { position: "absolute", left: 0, top: 0, bottom: 0, width: edge, ...line } },
          { name: "line", style: { alignItems: "center", grow: 1 }, parts: item },
        ],
      },
    ],
  });
}

/// The digits in both columns stand where those of ../gtk-look do, so a cell has the same padding.
const CELL = 4;

export function treeItem(facts) {
  const ink = 0.7;
  facts.paint("tree", "arrow.color", `$viewText/${ink}`, { ground: "$view" });
  return plainTreeItem(facts, { padding: CELL, rows: rowColors(facts), ink });
}
