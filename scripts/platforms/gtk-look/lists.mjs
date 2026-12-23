// Rows in lists, tables and trees.
import { DISABLED, look, mark, text } from "./shared.mjs";

const rowColors = (facts) => [
  { if: ["hovered"], style: { background: facts.paint("list-row-hovered", "fill", "$text/0.04", { ground: "$view" }) } },
  { if: ["selected"], style: { background: facts.paint("list-row-selected", "fill", "$accent/0.25", { ground: "$view" }) } },
  { if: ["selected", "hovered"], style: { background: facts.paint("list-row-selected-hovered", "fill", "$accent/0.32", { ground: "$view" }) } },
];

export const list = (facts) =>
  look({
    name: "list",
    style: { direction: "column", width: "fill", background: facts.paint("list", "view", "$view"), color: facts.ink("list", "label", "$text") },
    parts: [{ name: "items", style: { direction: "column" }, slot: "content" }],
  });

export const listRow = (facts) =>
  look({
    name: "row",
    type: "body",
    style: { alignItems: "center", width: "fill", padding: facts.label("list-row").frame.x, gap: 6, color: "$text" },
    when: rowColors(facts),
    parts: [
      { name: "leading", slot: "leading" },
      {
        name: "texts",
        style: { direction: "column", grow: 1, shrink: 1 },
        when: [{ if: ["disabled"], style: { opacity: DISABLED } }],
        parts: [
          { name: "title", slot: "title" },
          { name: "content", style: { direction: "column" }, slot: "content" },
          { name: "supporting-text", style: { opacity: 0.55 }, slot: "supporting-text" },
        ],
      },
      { name: "trailing", slot: "trailing" },
    ],
  });

/// GTK gives each column of a column view the width its content asks for, and the columns that
/// expand an equal share of the rest. The rows of a tree are nested, so its columns are equal.
export const table = (facts, id = "table") => {
  const [rows, content] = id === "table" ? [{ display: "table", tableLayout: "grow" }, { display: "table-row-group" }] : [{ direction: "column" }, { direction: "column" }];
  return look({
    name: "table",
    style: { ...rows, width: "fill", background: facts.paint(id, "view", "$view"), color: "$text" },
    parts: [{ name: "content", style: content, slot: "content" }],
  });
};

/// The mark of the column a table is sorted by, at the right end of its header.
const sorted = (name, glyph) => ({ ...mark(name, glyph, { color: "$text/0.15" }), only: [`current:${name}`] });

const TREE = "variant:tree-header";

/// A column view's row. Between two cells lies one point that shows no line.
export function tableRow(facts) {
  const [head, row] = [facts.node("table", "header"), facts.node("table", "row")];
  const tree = treeHeader(facts);
  const [first, second, edge] = [facts.label("table").frame, facts.label("table", 1).frame, facts.node("table", "button", 1)];
  const item = [{ name: "item", style: { grow: 1 }, slot: "item" }, sorted("ascending", "down"), sorted("descending", "up")];
  return look({
    name: "row",
    type: "body",
    // The height of a row of a table is its least one.
    style: { display: "table-row", height: row.height, color: facts.ink("table", "label", "$text", 2) },
    when: [
      { if: ["variant:header"], type: "head", style: { height: head.height, color: facts.ink("table", "label", "$text/0.4") } },
      { if: [TREE], type: "head", style: { display: "flex", width: "fill", height: "auto", minHeight: tree.minHeight, color: facts.ink("tree", "label", "$text/0.4") } },
      ...rowColors(facts),
    ],
    parts: [
      {
        name: "cell",
        // The columns share the width evenly and GTK gives them whole points, so a text
        // stays where its cell says.
        style: { display: "table-cell", verticalAlign: "middle", paddingX: first.x, grow: 1, pixelSnapping: "auto" },
        when: [
          // The columns the app does not let expand.
          { if: ["current:kept"], style: { grow: 0 } },
          // GTK centers a heading on whole points, the odd one below it.
          { if: ["variant:header"], style: { paddingBottom: head.height - 2 * first.y - first.height } },
          { if: ["!first"], style: { paddingStart: second.x - edge.x } },
          { if: [TREE], style: { display: "flex", alignItems: "center", flexBasis: 0, paddingX: tree.padding, paddingBottom: tree.below } },
          { if: [TREE, "!first"], style: { paddingStart: tree.padding + tree.apart } },
        ],
        repeat: "slot:content",
        parts: [tree.line, { name: "line", style: { alignItems: "center", grow: 1 }, parts: item }],
      },
    ],
  });
}

/// The text style, padding and height of a tree's header, whose cells have a line below them.
function treeHeader(facts) {
  const [button, second] = [facts.node("tree", "button", 1), facts.node("tree", "button")];
  const [label, beside] = [facts.label("tree", 1).frame, facts.label("tree").frame];
  const padding = label.x - button.x;
  const apart = beside.x - second.x - padding;
  const line = {
    name: "edge",
    only: [TREE],
    style: { position: "absolute", left: 0, right: 0, bottom: 0, height: 1, background: facts.paint("tree", "headerLine", "$border", { ground: "$view" }) },
    when: [{ if: ["!first"], style: { left: apart } }],
  };
  // The text lies in the middle of what the line leaves.
  return { minHeight: button.height, padding, apart, line, below: button.height - 2 * label.y - label.height };
}

/// The arrow of a row and the place it takes before the cell of the expander column. The same
/// two numbers stand in both columns of two pictures, so the distances come from equal glyphs.
function expanderPlace(facts, padding) {
  const [plain, moved] = ["tree", "tree-expander-second"].map((id) => facts.probe(id, "numbers"));
  const [arrow, size] = [facts.probe("tree", "arrow"), 16];
  // The arrow does not lie in the middle of its picture. A list button says how far below it is.
  const [shown, picture] = [facts.probe("drop-down-list", "arrow"), facts.node("drop-down-list", "arrow")];
  const lower = shown.y + shown.height / 2 - picture.y - picture.height / 2;
  const height = plain[1].y - plain[0].y;
  const [centre, middle] = [arrow.x + arrow.width / 2, arrow.y + arrow.height / 2 - facts.node("tree", "button").height];
  const width = Math.round(moved[0].x + moved[0].width - plain[0].x - plain[0].width);
  const indent = Math.round(moved[1].x - plain[1].x) - width;
  return { height, width, indent, start: centre - size / 2 - padding, top: middle - lower - size / 2 };
}

/// A row of a tree. `padding` is that of a cell, `rows` the rules of its colors, and `ink` the opacity of the arrow.
export function treeItem(facts, { padding = treeHeader(facts).padding, rows = rowColors(facts), ink = DISABLED } = {}) {
  const { height, width, indent, start, top } = expanderPlace(facts, padding);
  const chevron = (name, glyph, conditions) => ({ ...mark(name, glyph, { position: "absolute", left: start, top, opacity: ink }), only: conditions });
  const arrows = [chevron("open", "down", ["expanded"]), chevron("closed", "right", ["!expanded", "has:children"])];
  const cell = { alignItems: "center", minWidth: 0, paddingX: padding };
  const place = { name: "place", style: { width, height, marginStart: { times: "depth", by: indent } }, parts: arrows };
  return {
    ...look({
      name: "item",
      style: { direction: "column", width: "fill" },
      parts: [
        {
          name: "row",
          type: "body",
          style: { minHeight: height, width: "fill" },
          when: rows,
          parts: [
            { name: "cell", style: { ...cell, grow: 1, flexBasis: 0 }, repeat: "slot:cells", parts: [{ ...place, only: ["current:expander"] }, { name: "item", style: { whiteSpace: "nowrap", grow: 1, minWidth: 0 }, slot: "item" }] },
            { name: "alone", only: ["!slot:cells"], style: cell, parts: [place, { name: "icon", style: { square: 16, marginEnd: 4 }, slot: "icon" }, text("label"), text("title")] },
          ],
        },
        { name: "content", type: "body", style: { direction: "column" }, when: [{ if: ["!expanded"], style: { display: "none" } }, { if: ["!slot:cells"], style: { paddingStart: indent } }], slot: "content" },
      ],
    }),
    defaults: { expander: 0, depth: 0 },
  };
}
