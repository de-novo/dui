// The parts of lists, grids and tables that show a model: the title of a section, the arrow and
// the indent of a row in a tree, the mark of a sorted column, and the cells of a grid.
import { look, mark } from "./shared.mjs";

/// The title of a section. In a table it takes the whole width below the header.
export function sectionTitle(facts, { type = "bold", ink = "$text" } = {}) {
  const [header, title] = [facts.node("list-view-sections", "header"), facts.label("list-view-sections").frame];
  const room = { paddingX: title.x, paddingTop: title.y, paddingBottom: header.height - title.y - title.height };
  const inside = [{ name: "content", style: { grow: 1 }, slot: "content" }];
  return look({
    name: "header",
    type,
    style: { width: "fill", color: facts.ink("list-view-sections", "label", ink) },
    when: [{ if: ["variant:table"], style: { display: "table-row" } }],
    parts: [
      { name: "title", only: ["!variant:table"], style: { grow: 1, ...room }, parts: inside },
      { name: "across", only: ["variant:table"], style: { display: "table-cell", columnSpan: "all", ...room }, parts: inside },
    ],
  });
}

/// The arrow of a row in a tree and what it opens. `depth` counts the rows above it; a row that
/// has nothing below it is moved by one more step, unless it is `bare`.
export function treeExpander(facts, ink = "$text") {
  const id = "list-view-tree";
  const [arrow, step] = [facts.node(id, "expander"), facts.node(id, "indent")];
  const gap = facts.node(id, "label").x - arrow.x - arrow.width;
  const colors = { color: facts.paint(id, "arrow.color", ink, { ground: "$view" }) };
  const chevron = (name, glyph, conditions) => ({ ...mark(name, glyph, colors), only: ["has:children", ...conditions] });
  return {
    ...look({
      name: "row",
      type: "body",
      style: { alignItems: "center", width: "fill", gap },
      parts: [
        { name: "indent", only: ["has:depth"], style: { shrink: 0, width: { times: "depth", by: step.width + gap, plus: -gap } } },
        chevron("open", "down", ["expanded"]),
        chevron("closed", "right", ["!expanded"]),
        { name: "leaf", only: ["!has:children", "!has:bare"], style: { shrink: 0, width: step.width } },
        { name: "content", style: { grow: 1, minWidth: 0 }, slot: "content" },
      ],
    }),
  };
}

/// The mark beside the title of the column a table is sorted by: up for a rising order. A column
/// that can be sorted keeps the room for it.
export function sortMarks(facts, colors) {
  const id = "table-sorted-ascending";
  const [title, place, head] = [facts.label(id).frame, facts.node(id, "sort-indicator"), facts.node(id, "header")];
  const plain = facts.label("table").frame;
  const below = head.height - 2 * plain.y - plain.height;
  const top = place.y + (place.height - place.width) / 2;
  const apart = { shrink: 0, marginStart: place.x - title.x - title.width };
  // The mark stands in the middle of its place, which a title of another height does not move.
  const style = { ...colors, ...apart, marginTop: 2 * top + place.width - (head.height - below) };
  const marks = [["ascending", "up"], ["descending", "down"]].map(([order, glyph]) => ({ ...mark(`sorted-${order}`, glyph, style), only: ["variant:header", `current:${order}`] }));
  return [...marks, { name: "sorted-room", only: ["variant:header", "current:sortable", "!current:ascending", "!current:descending"], style: { ...apart, width: place.width } }];
}

const ICONS = "variant:icons";
/// The room that a cell of an icon view keeps above and below its text.
const TEXT_ROOM = 2;

/// The cells of a grid. One whose number of columns is known takes `share` of the width. An icon
/// view gives every cell the same width, in which its text wraps, and as much height as the
/// highest of its line has. `picture` is the height of the picture, which GTK draws smaller.
export function gridCell(facts, chosen) {
  const [cell, label] = [facts.node("grid-list-view", "child"), facts.label("grid-list-view").frame];
  if (cell.height !== label.height + 2 * label.y) throw new Error("a cell of a grid has more room below its text than above it");
  const [plain, framed] = ["grid-list-icons-text", "grid-list-icons"].map((id) => facts.probe(id, "cell"));
  const pad = (plain.height - label.height) / 2;
  const picture = facts.case("grid-list-icons").content[0].numbers.picture;
  if (framed.height !== plain.height + picture) throw new Error("an icon view leaves room between a picture and its text");
  const icons = { direction: "column", alignItems: "center", width: plain.width, padding: pad - TEXT_ROOM, borderRadius: facts.radius("grid-list-icons-text") };
  return look(
    {
      name: "cell",
      type: "body",
      style: { alignItems: "center", padding: label.x, borderRadius: facts.radius("grid-list-view") },
      when: [{ if: ["has:share"], style: { width: { times: "share", percent: 100 } } }, { if: [ICONS], style: icons }, { if: ["selected"], style: chosen }],
      parts: [
        { name: "picture", only: [ICONS, "slot:icon"], style: { shrink: 0, alignItems: "center", justifyContent: "center", minHeight: 16 }, when: [{ if: ["has:picture"], style: { height: { times: "picture", by: 1 } } }], parts: [{ name: "icon", style: { square: 16 }, slot: "icon" }] },
        { name: "title", only: [ICONS], style: { width: "fill", minWidth: 0, justifyContent: "center", textAlign: "center", paddingY: TEXT_ROOM }, slot: "title" },
        { name: "content", only: [`!${ICONS}`], style: { direction: "column", grow: 1, minWidth: 0 }, slot: "content" },
      ],
    },
    [{ if: [ICONS, "slot:icon", "!has:picture"], what: "The height of the picture, which the cell keeps free" }],
  );
}

export function grid(facts, style) {
  const [first, below] = [facts.probe("grid-list-icons-text", "cell"), facts.node("grid-list-view", "child", 2)];
  if (below.y !== facts.node("grid-list-view", "child").height) throw new Error("a grid has room between its lines");
  // The second cell stands after the margin, the first one and the gap, which is as wide as the margin.
  const room = first.x - first.y - first.width;
  return look(
    {
      name: "list",
      style: { width: "fill", ...style },
      parts: [{ name: "items", style: { wrap: "wrap", width: "fill" }, when: [{ if: [ICONS], style: { padding: first.y, gap: room, alignContent: "start" } }], slot: "content" }],
    },
    [{ if: [ICONS], what: "A number of columns that the app sets below the one that fits" }],
  );
}
