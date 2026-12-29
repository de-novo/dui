// Rows in lists, tables and trees.
import { sortMarks } from "../../../target/look-tools/look-facts.cjs";
import { DISABLED, look, mark, text } from "./shared.mjs";

const rowColors = (facts) => [
  { if: ["hovered"], style: { background: facts.paint("list-row-hovered", "fill", "$text/0.04", { ground: "$view" }) } },
  { if: ["selected"], style: { background: facts.paint("list-row-selected", "fill", "$accent/0.25", { ground: "$view" }) } },
  { if: ["selected", "hovered"], style: { background: facts.paint("list-row-selected-hovered", "fill", "$accent/0.32", { ground: "$view" }) } },
];

/// What a list or a table with lines tells its rows.
export const handing = (entry, ...numbers) => ({ ...entry, hands: numbers.map((name) => `number:${name}`) });

/// A line in the color of the view, whether or not the row beside it is selected.
export const rowLine = (color, place) => ({ name: "row-line", style: { position: "absolute", left: 0, right: 0, height: 1, background: color, ...place } });

export const list = (facts) =>
  handing(look({
    name: "list",
    style: { direction: "column", width: "fill", background: facts.paint("list", "view", "$view"), color: facts.ink("list", "label", "$text") },
    parts: [{ name: "items", style: { direction: "column" }, slot: "content" }],
  }), "lines");

export const listRow = (facts) =>
  look({
    name: "row",
    type: "body",
    style: { alignItems: "center", width: "fill", padding: facts.label("list-row").frame.x, gap: 6, color: "$text" },
    when: [...rowColors(facts), { if: ["has:lines"], style: { marginBottom: 1 } }],
    parts: [
      { ...rowLine("$border over $view", { bottom: -1 }), only: ["has:lines"] },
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
  const [rows, content] = id === "table" ? [{ direction: "column" }, { display: "table", tableLayout: "grow", width: "fill" }] : [{ direction: "column" }, { direction: "column" }];
  return handing(look({
    name: "table",
    style: { ...rows, width: "fill", background: facts.paint(id, "view", "$view"), color: "$text" },
    parts: [{ name: "content", style: content, slot: "content" }],
  }), "row-lines", "column-lines");
};

const TREE = "variant:tree-header";
/// The mark of the column a tree is sorted by, at the right end of its header.
const sorted = (name, glyph) => ({ ...mark(name, glyph, { color: "$text/0.15" }), only: [TREE, `current:${name}`] });

/// The lines between the cells of a column view: above every row below the header, and before
/// every column but the first.
const ROW_LINED = ["has:row-lines", "!variant:header|tree-header"];
const cellLines = [
  { name: "row-line", only: ROW_LINED, style: { position: "absolute", left: 0, right: 0, top: 0, height: 1, background: "$border over $view" } },
  { name: "column-line", only: ["has:column-lines", "!first"], style: { position: "absolute", left: 0, top: 0, bottom: 0, width: 1, background: "$border" } },
];

/// A column view's row. Between two cells lies one point that shows no line.
export function tableRow(facts) {
  const [head, row] = [facts.node("table", "header"), facts.node("table", "row")];
  const tree = treeHeader(facts);
  const [first, second, edge] = [facts.label("table").frame, facts.label("table", 1).frame, facts.node("table", "button", 1)];
  const item = [{ name: "item", style: { grow: 1 }, when: [{ if: ["variant:header"], style: { grow: 0 } }], slot: "item" }, sorted("ascending", "down"), sorted("descending", "up"), ...sortMarks(facts, { color: facts.paint("table-sorted-ascending", "sorted.color", "$text/0.15", { ground: "$view" }) })];
  return look({
    name: "row",
    type: "body",
    // The height of a row of a table is its least one.
    style: { display: "table-row", height: row.height, color: facts.ink("table", "label", "$text", 2) },
    when: [
      { if: ["variant:header"], type: "head", style: { height: head.height, color: facts.ink("table", "label", "$text/0.4") } },
      { if: [TREE], type: "head", style: { display: "flex", width: "fill", height: "auto", minHeight: tree.minHeight, color: facts.ink("tree", "label", "$text/0.4") } },
      ...rowColors(facts),
      { if: ROW_LINED, style: { height: row.height + 1 } },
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
          { if: ROW_LINED, style: { paddingTop: 1 } },
          { if: [TREE], style: { display: "flex", alignItems: "center", flexBasis: 0, paddingX: tree.padding, paddingBottom: tree.below } },
          { if: [TREE, "!first"], style: { paddingStart: tree.padding + tree.apart } },
        ],
        repeat: "slot:content",
        parts: [tree.line, ...cellLines, { name: "line", style: { alignItems: "center", grow: 1 }, parts: item }],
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

/// The room of a cell above and below its text, as `tree-two-paragraphs` shows it. A bar fills
/// the whole height. A wheel stands in the middle of its cell with less room (`tree-spinner-0`).
const CELL_ROOM = 2;
const WHEEL_ROOM = 1;
/// A picture has no padding of its own and the text after it half of a cell's (`tree-expander-pictures`).
const ICON_ROOM = 2;

/// A row of a tree. `padding` is that of a cell, `rows` the rules of its colors, and `ink` the opacity of the arrow.
export function treeItem(facts, { padding = treeHeader(facts).padding, rows = rowColors(facts), ink = DISABLED } = {}) {
  const { height, width, indent, start, top } = expanderPlace(facts, padding);
  const chevron = (name, glyph, conditions) => ({ ...mark(name, glyph, { position: "absolute", left: start, top, opacity: ink }), only: conditions });
  const arrows = [chevron("open", "down", ["expanded"]), chevron("closed", "right", ["!expanded", "has:children"])];
  const cell = { alignItems: "center", minWidth: 0, paddingX: padding };
  // An editor lies over its cell and the rows below, and does not make the row higher.
  const edited = (style) => ["number-field", "drop-down-list"].map((kind) => ({ if: [`item:${kind}`], style }));
  const place = { name: "place", style: { width, height, marginStart: { times: "depth", by: indent } }, parts: arrows, when: [{ if: ["has:flat"], style: { width: 0, height: 0 } }] };
  return {
    ...look({
      name: "item",
      style: { direction: "column", width: "fill" },
      parts: [
        {
          name: "row",
          type: "body",
          style: { minHeight: height, width: "fill" },
          when: [...rows, { if: ["has:flat"], style: { minHeight: 0 } }],
          parts: [
            { name: "cell", style: { ...cell, grow: 1, flexBasis: 0 }, when: [{ if: ["item:progress-bar"], style: { alignItems: "stretch" } }, ...edited({ paddingX: 0, minHeight: height, alignItems: "start" })], repeat: "slot:cells", parts: [{ ...place, only: ["current:expander"] }, { name: "item", style: { whiteSpace: "pre", grow: 1, minWidth: 0, paddingY: CELL_ROOM }, when: [{ if: ["item:progress-bar"], style: { paddingY: 0 } }, { if: ["item:progress-ring"], style: { justifyContent: "center", paddingY: WHEEL_ROOM } }, ...edited({ zIndex: 1, height: 0, paddingY: 0 })], slot: "item" }] },
            { name: "alone", only: ["!slot:cells"], style: cell, parts: [place, { name: "icon", style: { square: 16, marginStart: -ICON_ROOM, marginEnd: ICON_ROOM }, slot: "icon" }, text("label"), text("title")] },
          ],
        },
        { name: "content", type: "body", style: { direction: "column" }, when: [{ if: ["!expanded"], style: { display: "none" } }, { if: ["!slot:cells"], style: { paddingStart: indent } }], slot: "content" },
      ],
    }),
    defaults: { expander: 0, depth: 0 },
  };
}
